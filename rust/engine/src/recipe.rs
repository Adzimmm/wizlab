//! Recipes: what happens to a picture, step by step, and how the result is written. Every image tool is a small one.

use crate::files::*;
use crate::images::*;
use image::{DynamicImage, GenericImageView, Rgba, RgbaImage, imageops, imageops::FilterType};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// A ready size for a place where pictures are posted.
pub struct Social {
    pub name: &'static str,
    pub w: u32,
    pub h: u32,
    /// the largest file that place takes, in bytes; 0 when it does not matter
    pub most: u64,
}
pub const SOCIAL: &[Social] = &[
    Social { name: "Instagram Square", w: 1080, h: 1080, most: 0 },
    Social { name: "Instagram Portrait", w: 1080, h: 1350, most: 0 },
    Social { name: "Instagram Story", w: 1080, h: 1920, most: 0 },
    Social { name: "TikTok", w: 1080, h: 1920, most: 0 },
    Social { name: "Shopee Product", w: 1024, h: 1024, most: 2_000_000 },
    Social { name: "YouTube Thumbnail", w: 1280, h: 720, most: 2_000_000 },
];
pub const RATIOS: &[(&str, f32)] = &[("1:1", 1.0), ("4:5", 0.8), ("3:2", 1.5), ("16:9", 16.0 / 9.0), ("9:16", 9.0 / 16.0)];

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Fit {
    /// covers the whole size, and what sticks out is cut
    Fill,
    /// all of the picture, on white
    White,
    /// all of the picture, on a blurred copy of itself
    Blur,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Mark {
    pub text: String,
    /// a picture instead of the words
    pub logo: Option<PathBuf>,
    /// 0..9 from the top left, row by row; 9 covers everything
    pub place: u8,
    /// part of the picture's width, 0..1
    pub size: f32,
    pub strength: f32,
    pub dark: bool,
}
impl Default for Mark {
    fn default() -> Mark {
        Mark { text: "WizLab".into(), logo: None, place: 8, size: 0.25, strength: 0.6, dark: false }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Step {
    /// longest edge; 0 keeps the size
    Resize(u32),
    Social { to: u8, fit: Fit },
    /// aspect, and where the cut sits: 0 top or left, .5 middle, 1 bottom or right
    Crop { ratio: u8, at: f32 },
    /// quarter turns clockwise, then mirrored left to right and top to bottom
    Turn { turns: u8, x: bool, y: bool },
    Mark(Mark),
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Out {
    /// `None` keeps the format of the original
    pub format: Option<Format>,
    pub quality: u8,
    /// the largest file, in bytes; 0 for any
    pub most: u64,
    /// the new name: {name}, {n}, {date}, {w} and {h} are filled in; empty keeps the name
    pub names: String,
    pub first: u32,
}
impl Default for Out {
    fn default() -> Out {
        Out { format: None, quality: 80, most: 0, names: String::new(), first: 1 }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct Recipe {
    pub name: String,
    pub steps: Vec<Step>,
    pub out: Out,
}

pub struct Made {
    pub data: Vec<u8>,
    pub ext: &'static str,
    pub stem: String,
    pub w: u32,
    pub h: u32,
}

impl Recipe {
    /// How large a drawing has to be made so that every step has enough to work with.
    fn need(&self) -> u32 {
        self.steps.iter().map(|s| match s { Step::Resize(e) => *e, Step::Social { to, .. } => { let s = social(*to); s.w.max(s.h) * 2 } _ => 0 }).max().unwrap_or(0)
    }
    /// Makes the finished picture. `n` is its place in the batch, from 0.
    pub fn run(&self, p: &Path, n: usize) -> Res<Made> {
        let img = self.apply(decode_at(p, self.need())?, 1.0)?;
        let f = self.out.format.unwrap_or_else(|| Format::of(p));
        let social = self.steps.iter().filter_map(|s| match s { Step::Social { to, .. } => Some(social(*to).most).filter(|&m| m > 0), _ => None }).min();
        let most = [Some(self.out.most).filter(|&m| m > 0), social].into_iter().flatten().min().unwrap_or(0);
        let (data, ext) = within(&img, f, self.out.quality, most)?;
        let (w, h) = img.dimensions();
        Ok(Made { data, ext, stem: rename(&self.out.names, p, n as u32 + self.out.first, w, h), w, h })
    }
    /// The steps without the file. `k` is how large this copy is beside the original, for previews.
    pub fn apply(&self, img: DynamicImage, k: f32) -> Res<DynamicImage> {
        self.steps.iter().try_fold(img, |i, s| step(i, s, k))
    }
}

pub fn social(i: u8) -> &'static Social {
    &SOCIAL[(i as usize).min(SOCIAL.len() - 1)]
}

fn step(img: DynamicImage, s: &Step, k: f32) -> Res<DynamicImage> {
    let px = |v: u32| ((v as f32 * k).round() as u32).max(1);
    Ok(match s {
        Step::Resize(0) => img,
        Step::Resize(e) => shrink(img, px(*e)),
        Step::Crop { ratio, at } => {
            let (x, y, w, h) = cut(img.width(), img.height(), RATIOS[(*ratio as usize).min(RATIOS.len() - 1)].1, *at);
            img.crop_imm(x, y, w, h)
        }
        Step::Turn { turns, x, y } => {
            let img = match turns % 4 { 1 => img.rotate90(), 2 => img.rotate180(), 3 => img.rotate270(), _ => img };
            let img = if *x { img.fliph() } else { img };
            if *y { img.flipv() } else { img }
        }
        Step::Social { to, fit } => {
            let s = social(*to);
            // a preview is never made larger than it is
            let k = k.min(1.0);
            let (w, h) = (((s.w as f32 * k) as u32).max(1), ((s.h as f32 * k) as u32).max(1));
            if *fit == Fit::Fill {
                return Ok(img.resize_to_fill(w, h, FilterType::Lanczos3));
            }
            let mut back = if *fit == Fit::White {
                RgbaImage::from_pixel(w, h, Rgba([255; 4]))
            } else {
                // blurred while it is tiny, which costs nothing and looks the same
                let tiny = img.resize_to_fill((w / 24).max(2), (h / 24).max(2), FilterType::Triangle).to_rgba8();
                let mut b = imageops::resize(&imageops::blur(&tiny, 2.0), w, h, FilterType::CatmullRom);
                b.pixels_mut().for_each(|p| *p = Rgba([(p[0] as f32 * 0.8) as u8, (p[1] as f32 * 0.8) as u8, (p[2] as f32 * 0.8) as u8, 255]));
                b
            };
            let top = img.resize(w, h, FilterType::Lanczos3).to_rgba8();
            imageops::overlay(&mut back, &top, ((w - top.width()) / 2) as i64, ((h - top.height()) / 2) as i64);
            DynamicImage::ImageRgba8(back)
        }
        Step::Mark(m) => mark(img, m)?,
    })
}

/// The words as a picture, `wide` pixels across, with a soft edge in the other shade so that they can be read anywhere.
fn words(text: &str, wide: u32, dark: bool) -> Res<RgbaImage> {
    use resvg::{tiny_skia, usvg};
    let esc: String = text.chars().filter(|c| !c.is_control()).map(|c| match c { '&' => "&amp;".into(), '<' => "&lt;".into(), c => c.to_string() }).collect();
    let (ink, edge) = if dark { ("#000", "#fff") } else { ("#fff", "#000") };
    let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="10000" height="200"><text x="100" y="120" font-family="Inter" font-weight="700" font-size="80" fill="{ink}" stroke="{edge}" stroke-opacity=".35" stroke-width="3" paint-order="stroke">{esc}</text></svg>"##);
    let o = usvg::Options { fontdb: fonts(), ..Default::default() };
    let tree = usvg::Tree::from_str(&svg, &o).map_err(|e| e.to_string())?;
    let b = tree.root().abs_stroke_bounding_box();
    if b.width() < 1.0 {
        return Err("Type the words for the watermark.".into());
    }
    let k = wide as f32 / b.width();
    let mut px = tiny_skia::Pixmap::new(wide.max(1), ((b.height() * k).ceil() as u32).max(1)).ok_or("The watermark is too large.")?;
    resvg::render(&tree, tiny_skia::Transform::from_translate(-b.x(), -b.y()).post_scale(k, k), &mut px.as_mut());
    let raw = px.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
    RgbaImage::from_raw(px.width(), px.height(), raw).ok_or_else(|| "The watermark is too large.".into())
}

fn mark(img: DynamicImage, m: &Mark) -> Res<DynamicImage> {
    let (w, h) = img.dimensions();
    let wide = ((w as f32 * m.size.clamp(0.02, 1.0)) as u32).max(1);
    let mut s = match &m.logo {
        Some(p) => {
            let l = decode_at(p, wide.max(64)).map_err(|e| format!("The logo cannot be used. {e}"))?;
            // a tall logo is held by the height, so it always fits
            l.resize(wide, ((h as f32 * m.size.clamp(0.02, 1.0)) as u32).max(1), FilterType::Lanczos3).to_rgba8()
        }
        None if m.text.trim().is_empty() => return Err("Type the words for the watermark.".into()),
        None => words(&m.text, wide, m.dark)?,
    };
    if s.height() > h {
        s = DynamicImage::ImageRgba8(s).resize(w, h, FilterType::Lanczos3).to_rgba8();
    }
    s.pixels_mut().for_each(|p| p[3] = (p[3] as f32 * m.strength.clamp(0.0, 1.0)) as u8);
    let alpha = img.color().has_alpha();
    let mut out = img.to_rgba8();
    if m.place >= 9 {
        let (gx, gy) = (s.width() as i64 * 3 / 2, (s.height() as i64 * 4).max(s.width() as i64 / 2));
        for (row, y) in (0..h as i64 + gy).step_by(gy.max(1) as usize).enumerate() {
            for x in (-(row as i64 % 2) * gx / 2..w as i64).step_by(gx.max(1) as usize) {
                imageops::overlay(&mut out, &s, x, y);
            }
        }
    } else {
        let gap = (w.min(h) as f32 * 0.03) as i64;
        let at = |i: u8, all: u32, own: u32| match i { 0 => gap, 1 => (all as i64 - own as i64) / 2, _ => all as i64 - own as i64 - gap };
        imageops::overlay(&mut out, &s, at(m.place % 3, w, s.width()), at(m.place / 3, h, s.height()));
    }
    let out = DynamicImage::ImageRgba8(out);
    Ok(if alpha { out } else { DynamicImage::ImageRgb8(out.into_rgb8()) })
}

/// Writes a picture so that its file is not larger than `most`: first with less quality, then with fewer pixels.
pub fn within(img: &DynamicImage, f: Format, quality: u8, most: u64) -> Res<(Vec<u8>, &'static str)> {
    let first = encode(img, f, quality)?;
    if most == 0 || first.0.len() as u64 <= most {
        return Ok(first);
    }
    if first.1 != "png" && f.lossy() {
        let (mut lo, mut hi, mut best) = (30, quality.max(31), None);
        while lo < hi {
            let q = lo + (hi - lo) / 2;
            let r = encode(img, f, q)?;
            if r.0.len() as u64 <= most {
                best = Some(r);
                lo = q + 1;
            } else {
                hi = q;
            }
        }
        if let Some(b) = best {
            return Ok(b);
        }
    }
    let mut k = 0.85f32;
    while k > 0.05 {
        let small = img.resize(((img.width() as f32 * k) as u32).max(1), ((img.height() as f32 * k) as u32).max(1), FilterType::Lanczos3);
        let r = encode(&small, f, quality.min(70))?;
        if r.0.len() as u64 <= most {
            return Ok(r);
        }
        k *= 0.8;
    }
    Err(format!("This image cannot be made smaller than {}.", size(most)))
}

/// A new name made from a pattern. `{n}` counts; `{nnn}` counts with zeros in front.
pub fn rename(pattern: &str, p: &Path, n: u32, w: u32, h: u32) -> String {
    let old = stem(p);
    if pattern.trim().is_empty() {
        return old;
    }
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(j) = rest.find('}') else { break };
        let key = &rest[1..j];
        match key {
            "name" => out.push_str(&old),
            "date" => out.push_str(&date(std::fs::metadata(p).and_then(|m| m.modified()).ok())),
            "w" => out.push_str(&w.to_string()),
            "h" => out.push_str(&h.to_string()),
            k if !k.is_empty() && k.chars().all(|c| c == 'n') => out.push_str(&format!("{n:0>wide$}", wide = k.len())),
            _ => out.push_str(&rest[..=j]),
        }
        rest = &rest[j + 1..];
    }
    out.push_str(rest);
    out
}

/// The day a file was changed, as 2026-12-31.
fn date(t: Option<std::time::SystemTime>) -> String {
    let days = t.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() / 86400) as i64 + 719_468;
    let era = days / 146_097;
    let doe = days % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + (m <= 2) as i64)
}

/// Recipes to begin with.
pub fn starters() -> Vec<Recipe> {
    let r = |name: &str, steps, format, quality, most| Recipe { name: name.into(), steps, out: Out { format: Some(format), quality, most, ..Default::default() } };
    vec![
        r("Web ready", vec![Step::Resize(1920)], Format::WebP, 80, 0),
        r("Shopee photos", vec![Step::Social { to: 4, fit: Fit::White }, Step::Mark(Mark { text: "Your shop".into(), dark: true, ..Default::default() })], Format::Jpeg, 90, 2_000_000),
        r("Small to send", vec![Step::Resize(1280)], Format::Jpeg, 70, 500_000),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn photo(w: u32, h: u32) -> DynamicImage {
        DynamicImage::ImageRgba8(RgbaImage::from_fn(w, h, |x, y| Rgba([(x * 7) as u8, (y * 5) as u8, 90, 255])))
    }
    fn one(i: DynamicImage, s: Step) -> DynamicImage {
        step(i, &s, 1.0).unwrap()
    }

    #[test]
    fn cut_turn_and_mirror() {
        let i = photo(40, 20);
        assert_eq!(one(i.clone(), Step::Crop { ratio: 0, at: 0.5 }).dimensions(), (20, 20));
        assert_eq!(one(i.clone(), Step::Crop { ratio: 0, at: 1.0 }).get_pixel(0, 0), i.get_pixel(20, 0));
        let t = |turns, x, y| Step::Turn { turns, x, y };
        assert_eq!(one(i.clone(), t(1, false, false)).get_pixel(0, 0), i.get_pixel(0, 19));
        assert_eq!(one(i.clone(), t(3, false, false)).get_pixel(0, 0), i.get_pixel(39, 0));
        assert_eq!(one(i.clone(), t(0, true, true)).get_pixel(0, 0), i.get_pixel(39, 19));
        assert_eq!(one(i.clone(), Step::Resize(10)).dimensions(), (10, 5));
        assert_eq!(one(i, Step::Resize(100)).dimensions(), (40, 20));
    }

    #[test]
    fn sizes_for_every_place() {
        for (n, s) in SOCIAL.iter().enumerate() {
            for fit in [Fit::Fill, Fit::White, Fit::Blur] {
                let o = one(photo(300, 200), Step::Social { to: n as u8, fit });
                assert_eq!(o.dimensions(), (s.w, s.h), "{}", s.name);
            }
        }
        assert_eq!(one(photo(300, 100), Step::Social { to: 0, fit: Fit::White }).get_pixel(5, 5), Rgba([255; 4]));
    }

    #[test]
    fn marks_go_where_they_should() {
        let white = DynamicImage::ImageRgb8(image::RgbImage::from_pixel(400, 300, image::Rgb([255; 3])));
        let touched = |o: &DynamicImage, x0: u32, y0: u32| (x0..x0 + 200).any(|x| (y0..y0 + 150).any(|y| o.get_pixel(x, y)[0] < 200));
        for place in [0u8, 2, 6, 8] {
            let o = one(white.clone(), Step::Mark(Mark { text: "Ada <&>".into(), place, dark: true, strength: 1.0, ..Default::default() }));
            for (k, (x, y)) in [(0, (0, 0)), (2, (200, 0)), (6, (0, 150)), (8, (200, 150))] {
                assert_eq!(touched(&o, x, y), k == place, "{place} {k}");
            }
            assert!(!o.color().has_alpha());
        }
        let all = one(white.clone(), Step::Mark(Mark { place: 9, dark: true, strength: 1.0, size: 0.2, ..Default::default() }));
        assert!([(0, 0), (200, 0), (0, 150), (200, 150)].iter().all(|&(x, y)| touched(&all, x, y)));
        // a logo taller than the picture still fits
        let d = tempfile::tempdir().unwrap();
        let logo = d.path().join("l.png");
        photo(10, 900).save(&logo).unwrap();
        one(white.clone(), Step::Mark(Mark { logo: Some(logo), size: 1.0, ..Default::default() }));
        assert!(step(white, &Step::Mark(Mark { text: " ".into(), ..Default::default() }), 1.0).is_err());
    }

    #[test]
    fn a_whole_recipe() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("Kopi 1.png");
        photo(3000, 1500).save(&src).unwrap();
        let r = &starters()[0];
        let m = r.run(&src, 0).unwrap();
        assert_eq!((m.w, m.h, m.ext, m.stem.as_str()), (1920, 960, "webp", "Kopi 1"));
        let mut r = starters()[1].clone();
        r.out.names = "kedai-{nn}".into();
        let m = r.run(&src, 4).unwrap();
        assert_eq!((m.w, m.h, m.ext, m.stem.as_str()), (1024, 1024, "jpg", "kedai-05"));
        // kept as it was
        assert_eq!(Recipe::default().run(&src, 0).unwrap().ext, "png");
    }

    #[test]
    fn files_stay_under_a_limit() {
        // noise is the hardest thing to make small
        let mut s = 1u32;
        let noise = DynamicImage::ImageRgb8(image::RgbImage::from_fn(700, 500, |_, _| { s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); image::Rgb([(s >> 24) as u8, (s >> 16) as u8, (s >> 8) as u8]) }));
        for f in [Format::Jpeg, Format::WebP, Format::Png] {
            let (data, _) = within(&noise, f, 90, 60_000).unwrap();
            assert!(data.len() <= 60_000, "{f:?} {}", data.len());
        }
    }

    #[test]
    fn names() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("IMG_1.jpg");
        std::fs::write(&p, "x").unwrap();
        assert_eq!(rename("", &p, 1, 0, 0), "IMG_1");
        assert_eq!(rename("raya-{nnn}", &p, 7, 0, 0), "raya-007");
        assert_eq!(rename("{name} {w}x{h} {what} {", &p, 7, 10, 20), "IMG_1 10x20 {what} {");
        let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(951_782_400);
        assert_eq!(date(Some(t)), "2000-02-29");
        assert_eq!(date(Some(t + std::time::Duration::from_secs(86400 * 306))), "2000-12-31");
    }
}
