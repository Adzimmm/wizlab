//! Reading, changing and writing pictures.

use crate::files::*;
use image::{DynamicImage, GenericImageView, ImageDecoder, ImageFormat, RgbImage, RgbaImage, imageops::FilterType, metadata::Orientation};
use std::io::{Cursor, Read};
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Format {
    /// PNG when something can be seen through, JPEG when not
    Auto,
    Png,
    Jpeg,
    WebP,
    Heic,
    Tiff,
    Bmp,
    Gif,
    Jp2,
    Icns,
}
impl Format {
    pub fn name(self) -> &'static str {
        use Format::*;
        match self { Auto => "Auto", Png => "PNG", Jpeg => "JPEG", WebP => "WebP", Heic => "HEIC", Tiff => "TIFF", Bmp => "BMP", Gif => "GIF", Jp2 => "JP2", Icns => "ICNS" }
    }
    /// The format a file already has, as far as it can be written.
    pub fn of(p: &Path) -> Format {
        let f = match p.extension().unwrap_or_default().to_string_lossy().to_lowercase().as_str() {
            "jpg" | "jpeg" => Format::Jpeg,
            "webp" => Format::WebP,
            "heic" | "heif" => Format::Heic,
            "tif" | "tiff" => Format::Tiff,
            "bmp" => Format::Bmp,
            "gif" => Format::Gif,
            "jp2" => Format::Jp2,
            "icns" => Format::Icns,
            "svg" | "png" => Format::Png,
            _ => Format::Auto,
        };
        if Format::all().contains(&f) { f } else { Format::Auto }
    }
    /// What can be written here; macOS itself writes HEIC and JPEG 2000.
    pub fn all() -> &'static [Format] {
        use Format::*;
        if cfg!(target_os = "macos") { &[Png, Jpeg, WebP, Heic, Tiff, Bmp, Gif, Jp2, Icns] } else { &[Png, Jpeg, WebP, Tiff, Bmp, Gif, Icns] }
    }
    pub fn lossy(self) -> bool {
        matches!(self, Format::Auto | Format::Jpeg | Format::WebP | Format::Heic | Format::Jp2)
    }
}

const MOST: u64 = 100_000_000;

pub fn decode(p: &Path) -> Res<DynamicImage> {
    decode_at(p, 0)
}

/// `edge` matters only for SVG, which has no pixels of its own.
pub fn decode_at(p: &Path, edge: u32) -> Res<DynamicImage> {
    let e = p.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    if e == "svg" {
        return svg(&std::fs::read(p).map_err(|e| format!("The file could not be read: {e}"))?, edge);
    }
    if SYSTEM.contains(&e.as_str()) {
        return through_system(p);
    }
    own(p, true).or_else(|e| match e {
        Some(e) => Err(e),
        // a file whose name says one thing and whose content is another
        None => through_system(p),
    })
}

/// `None`: this is not a picture we can read, but the system may.
/// `turned`: whether what the file says about its orientation is to be followed.
fn own(p: &Path, turned: bool) -> Result<DynamicImage, Option<String>> {
    let data = std::fs::read(p).map_err(|e| Some(format!("The file could not be read: {e}")))?;
    let kind = image::guess_format(&data).ok().or_else(|| ImageFormat::from_path(p).ok()).ok_or(None)?;
    if pages(&data, kind) > 1 {
        return Err(Some("Animated and multi-page files are skipped, so nothing gets lost.".into()));
    }
    let mut rd = image::ImageReader::with_format(Cursor::new(&data), kind);
    rd.limits(image::Limits::no_limits());
    let mut d = rd.into_decoder().map_err(|_| None)?;
    let (w, h) = d.dimensions();
    if w as u64 * h as u64 > MOST {
        return Err(Some("Choose an image up to 100 megapixels.".into()));
    }
    let turn = d.orientation().ok().filter(|_| turned);
    let icc = d.icc_profile().ok().flatten();
    let mut img = DynamicImage::from_decoder(d).map_err(|_| Some("This image is damaged.".to_string()))?;
    if let Some(t) = turn {
        img.apply_orientation(t);
    }
    Ok(match icc {
        Some(icc) => to_srgb(img, &icc),
        None => img,
    })
}

/// How many pictures a file holds, as far as more than one matters.
fn pages(data: &[u8], kind: ImageFormat) -> usize {
    use image::AnimationDecoder;
    match kind {
        ImageFormat::Gif => image::codecs::gif::GifDecoder::new(Cursor::new(data)).map_or(1, |d| d.into_frames().take(2).count()),
        ImageFormat::WebP => image::codecs::webp::WebPDecoder::new(Cursor::new(data)).map_or(1, |d| 1 + d.has_animation() as usize),
        ImageFormat::Png => image::codecs::png::PngDecoder::new(Cursor::new(data)).map_or(1, |d| 1 + d.is_apng().unwrap_or(false) as usize),
        ImageFormat::Tiff => tiff_pages(data),
        _ => 1,
    }
}
fn tiff_pages(d: &[u8]) -> usize {
    let be = d.starts_with(b"MM");
    let n = |at: usize, len: usize| -> Option<usize> {
        let b = d.get(at..at + len)?;
        Some(b.iter().enumerate().fold(0, |v, (i, &x)| v | (x as usize) << (8 * if be { len - 1 - i } else { i })))
    };
    (|| {
        if n(2, 2)? != 42 {
            return None;
        }
        let first = n(4, 4)?;
        let next = n(first + 2 + n(first, 2)? * 12, 4)?;
        // a second directory that is only a small preview is not a page
        if next == 0 {
            return Some(1);
        }
        let small = (0..n(next, 2)?).any(|i| n(next + 2 + i * 12, 2) == Some(254) && n(next + 2 + i * 12 + 8, 4).is_some_and(|v| v & 1 == 1));
        Some(if small { 1 } else { 2 })
    })()
    .unwrap_or(1)
}

/// Cameras and phones write wider colours than most programs expect; the result is always sRGB.
fn to_srgb(img: DynamicImage, icc: &[u8]) -> DynamicImage {
    use moxcms::{ColorProfile, DataColorSpace, Layout, TransformOptions};
    let Ok(from) = ColorProfile::new_from_slice(icc) else { return img };
    if from.color_space != DataColorSpace::Rgb {
        return img;
    }
    let Ok(t) = from.create_transform_8bit(Layout::Rgba, &ColorProfile::new_srgb(), Layout::Rgba, TransformOptions::default()) else { return img };
    let alpha = img.color().has_alpha();
    let src = img.into_rgba8();
    let (w, h) = src.dimensions();
    let mut out = vec![0; src.len()];
    if t.transform(&src, &mut out).is_err() {
        return DynamicImage::ImageRgba8(src);
    }
    let out = DynamicImage::ImageRgba8(RgbaImage::from_raw(w, h, out).expect("the same size"));
    if alpha { out } else { DynamicImage::ImageRgb8(out.into_rgb8()) }
}

/// HEIC, camera RAW and the like: macOS turns them into a PNG first.
fn through_system(p: &Path) -> Res<DynamicImage> {
    let t = tempfile::Builder::new().suffix(".png").tempfile().map_err(|e| e.to_string())?;
    if !cfg!(target_os = "macos") {
        let sorry = |_| "This format cannot be read here. On a Mac, macOS helps with it.".to_string();
        let mut c = Command::new(crate::proc::need("ffmpeg")?);
        c.args(["-nostdin", "-v", "error", "-protocol_whitelist", "file"]);
        // phones keep a photo lying down in many tiles; ffmpeg joins them, but does not always stand it up
        let turns = turns_of(p);
        if turns.is_some() {
            c.arg("-noautorotate");
        }
        c.arg("-i").arg(p).args(["-frames:v", "1", "-y"]).arg(t.path());
        crate::proc::run(&mut c, &Default::default()).map_err(|e| sorry(e.text))?;
        let mut img = own(t.path(), turns.is_none()).map_err(|_| sorry(String::new()))?;
        for t in turns.into_iter().flatten() {
            img.apply_orientation(t);
        }
        return Ok(img);
    }
    sips(&["-s", "format", "png"], p, t.path()).map_err(|_| "macOS cannot read this image, or it is damaged.".to_string())?;
    own(t.path(), true).map_err(|e| e.unwrap_or_else(|| "macOS cannot read this image.".into()))
}
fn sips(how: &[&str], from: &Path, to: &Path) -> Res<()> {
    let ok = Command::new("/usr/bin/sips").args(how).arg(from).arg("--out").arg(to).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    if ok.is_ok_and(|s| s.success()) && bytes(to) > 0 { Ok(()) } else { Err("macOS could not convert this image.".into()) }
}

/// How a HEIC or AVIF photo is to be turned and mirrored, one after the other. `None` when it is another kind of file.
fn turns_of(p: &Path) -> Option<Vec<Orientation>> {
    let mut d = vec![];
    std::fs::File::open(p).ok()?.take(4_000_000).read_to_end(&mut d).ok()?;
    heif_turns(&d)
}
fn heif_turns(d: &[u8]) -> Option<Vec<Orientation>> {
    /// The boxes that lie one after another in `d`: their names and what is in them.
    fn boxes(mut d: &[u8]) -> Vec<(&[u8], &[u8])> {
        let mut out = vec![];
        while d.len() >= 8 {
            let mut n = u32::from_be_bytes(d[..4].try_into().unwrap()) as usize;
            let name = &d[4..8];
            let mut from = 8;
            if n == 1 && d.len() >= 16 {
                (n, from) = (u64::from_be_bytes(d[8..16].try_into().unwrap()).min(usize::MAX as u64) as usize, 16);
            } else if n == 0 {
                n = d.len();
            }
            if n < from {
                break;
            }
            out.push((name, &d[from.min(d.len())..n.min(d.len())]));
            d = &d[n.min(d.len())..];
        }
        out
    }
    fn child<'a>(d: &'a [u8], name: &[u8; 4]) -> Option<&'a [u8]> {
        boxes(d).into_iter().find(|b| b.0 == name).map(|b| b.1)
    }
    if d.get(4..8)? != b"ftyp" {
        return None;
    }
    let meta = child(d, b"meta")?.get(4..)?;
    let num = |d: &[u8], at: usize, len: usize| -> Option<usize> { Some(d.get(at..at + len)?.iter().fold(0, |v, b| v << 8 | *b as usize)) };
    let main = child(meta, b"pitm")?;
    let main = num(main, 4, if main.first()? == &0 { 2 } else { 4 })?;
    let props = child(meta, b"iprp")?;
    let list = boxes(child(props, b"ipco")?);
    let mut out = vec![];
    for (_, m) in boxes(props).into_iter().filter(|b| b.0 == b"ipma") {
        let (id_len, each) = (if m.first()? == &0 { 2 } else { 4 }, 1 + (m.get(3)? & 1) as usize);
        let mut at = 8;
        for _ in 0..num(m, 4, 4)? {
            let (id, n) = (num(m, at, id_len)?, num(m, at + id_len, 1)?);
            at += id_len + 1;
            if id == main {
                for i in 0..n {
                    // the highest bit only says how much it matters
                    let no = num(m, at + i * each, each)? & ((1 << (each * 8 - 1)) - 1);
                    match no.checked_sub(1).and_then(|i| list.get(i).copied()) {
                        // counted against the clock
                        Some((b"irot", v)) => out.push([Orientation::NoTransforms, Orientation::Rotate270, Orientation::Rotate180, Orientation::Rotate90][(v.first()? & 3) as usize]),
                        Some((b"imir", v)) => out.push(if v.first()? & 1 == 0 { Orientation::FlipVertical } else { Orientation::FlipHorizontal }),
                        _ => {}
                    }
                }
            }
            at += n * each;
        }
    }
    Some(out)
}

/// The fonts of this computer and Inter, looked for once.
pub(crate) fn fonts() -> std::sync::Arc<resvg::usvg::fontdb::Database> {
    static ALL: std::sync::OnceLock<std::sync::Arc<resvg::usvg::fontdb::Database>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut d = resvg::usvg::fontdb::Database::new();
        d.load_system_fonts();
        d.load_font_data(include_bytes!("../assets/Inter-Bold.ttf").to_vec());
        d.into()
    })
    .clone()
}
/// Small drawings are made large enough to stay sharp when nobody asks for a size.
pub fn svg(data: &[u8], edge: u32) -> Res<DynamicImage> {
    use resvg::{tiny_skia, usvg};
    let o = usvg::Options { fontdb: fonts(), ..Default::default() };
    let tree = usvg::Tree::from_data(data, &o).map_err(|_| "This SVG could not be drawn. Check that it is valid.".to_string())?;
    let s = tree.size();
    let most = s.width().max(s.height());
    let k = if edge > 0 { edge as f32 } else { most.clamp(4096.0, 10000.0) } / most;
    let (w, h) = (((s.width() * k).round() as u32).max(1), ((s.height() * k).round() as u32).max(1));
    if w as u64 * h as u64 > MOST {
        return Err("Choose an SVG up to 100 megapixels.".into());
    }
    let mut px = tiny_skia::Pixmap::new(w, h).ok_or("This SVG has no size.")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut px.as_mut());
    let raw = px.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
    Ok(DynamicImage::ImageRgba8(RgbaImage::from_raw(w, h, raw).ok_or("This SVG has no size.")?))
}

/// The part that stays when a picture is cut to an aspect: x, y, w, h.
pub fn cut(w: u32, h: u32, aspect: f32, at: f32) -> (u32, u32, u32, u32) {
    let (wf, hf, a) = (w as f64, h as f64, aspect as f64);
    let (cw, ch) = if wf / hf > a { (hf * a, hf) } else { (wf, wf / a) };
    let (cw, ch) = ((cw.round() as u32).clamp(1, w), (ch.round() as u32).clamp(1, h));
    (((w - cw) as f32 * at).round() as u32, ((h - ch) as f32 * at).round() as u32, cw, ch)
}

pub fn shrink(img: DynamicImage, edge: u32) -> DynamicImage {
    if edge > 0 && img.width().max(img.height()) > edge { fit(&img, edge, edge) } else { img }
}
/// As large as fits into `w` × `h`.
pub(crate) fn fit(img: &DynamicImage, w: u32, h: u32) -> DynamicImage {
    clean(img, |i| i.resize(w, h, FilterType::Lanczos3))
}
/// Fills `w` × `h`; what is too much is cut off around the middle.
pub(crate) fn fill(img: &DynamicImage, w: u32, h: u32) -> DynamicImage {
    clean(img, |i| i.resize_to_fill(w, h, FilterType::Lanczos3))
}
/// Colours count as much as they are visible. Without that, what lies hidden in the clear parts comes out as a dark edge.
fn clean(img: &DynamicImage, f: impl Fn(&DynamicImage) -> DynamicImage) -> DynamicImage {
    if !see_through(img) {
        return f(img);
    }
    let mut p = img.to_rgba16();
    for v in p.pixels_mut() {
        let a = v[3] as u32;
        (0..3).for_each(|c| v[c] = ((v[c] as u32 * a + 32767) / 65535) as u16);
    }
    let mut p = f(&DynamicImage::ImageRgba16(p)).into_rgba16();
    for v in p.pixels_mut().filter(|v| v[3] > 0) {
        let a = v[3] as u32;
        (0..3).for_each(|c| v[c] = ((v[c] as u32 * 65535 + a / 2) / a).min(65535) as u16);
    }
    let out = DynamicImage::ImageRgba16(p);
    if img.color().bytes_per_pixel() >= 6 { out } else { DynamicImage::ImageRgba8(out.into_rgba8()) }
}

fn see_through(img: &DynamicImage) -> bool {
    img.color().has_alpha() && img.pixels().any(|p| p.2[3] < 255)
}
fn on_white(img: &DynamicImage) -> RgbImage {
    if !img.color().has_alpha() {
        return img.to_rgb8();
    }
    let src = img.to_rgba8();
    let mut out = RgbImage::new(src.width(), src.height());
    for (o, p) in out.pixels_mut().zip(src.pixels()) {
        let a = p[3] as u32;
        for c in 0..3 {
            o[c] = ((p[c] as u32 * a + 255 * (255 - a) + 127) / 255) as u8;
        }
    }
    out
}

/// The finished file and its extension.
pub fn encode(img: &DynamicImage, f: Format, quality: u8) -> Res<(Vec<u8>, &'static str)> {
    let fail = |e: image::ImageError| format!("The image could not be written as {}: {e}", f.name());
    let mut out = Cursor::new(vec![]);
    let q = quality.clamp(5, 100);
    let ext = match f {
        Format::Auto => return encode(img, if see_through(img) { Format::Png } else { Format::Jpeg }, quality),
        Format::Png => {
            use image::codecs::png::{CompressionType, FilterType, PngEncoder};
            // 16-bit pictures keep their depth; an alpha channel that hides nothing is left out
            let plain = if img.color().has_alpha() && !see_through(img) { Some(if img.color().bytes_per_pixel() > 4 { DynamicImage::ImageRgb16(img.to_rgb16()) } else { DynamicImage::ImageRgb8(img.to_rgb8()) }) } else { None };
            plain.as_ref().unwrap_or(img).write_with_encoder(PngEncoder::new_with_quality(&mut out, CompressionType::Default, FilterType::Adaptive)).map_err(fail)?;
            "png"
        }
        Format::Jpeg => {
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, q).encode_image(&on_white(img)).map_err(fail)?;
            "jpg"
        }
        Format::WebP => {
            let px = img.to_rgba8();
            if px.width() > 16383 || px.height() > 16383 {
                return Err("WebP holds at most 16383 pixels on a side.".into());
            }
            let data = webp::Encoder::from_rgba(&px, px.width(), px.height()).encode_simple(false, q as f32).map_err(|e| format!("The image could not be written as WebP: {e:?}"))?;
            return Ok((data.to_vec(), "webp"));
        }
        Format::Tiff => {
            img.write_to(&mut out, ImageFormat::Tiff).map_err(fail)?;
            "tiff"
        }
        Format::Bmp => {
            on_white(img).write_to(&mut out, ImageFormat::Bmp).map_err(fail)?;
            "bmp"
        }
        Format::Gif => {
            img.to_rgba8().write_to(&mut out, ImageFormat::Gif).map_err(fail)?;
            "gif"
        }
        Format::Icns => return Ok((icns(img)?, "icns")),
        Format::Heic | Format::Jp2 => {
            let (kind, ext) = if f == Format::Heic { ("heic", "heic") } else { ("jp2", "jp2") };
            let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
            let (a, b) = (dir.path().join("a.png"), dir.path().join(format!("b.{ext}")));
            on_white(img).save(&a).map_err(fail)?;
            sips(&["-s", "format", kind, "-s", "formatOptions", &q.to_string()], &a, &b)?;
            return Ok((std::fs::read(b).map_err(|e| e.to_string())?, ext));
        }
    };
    Ok((out.into_inner(), ext))
}

/// A Mac icon: the picture in the middle of a clear square, at every size from 16 to 1024 pixels.
pub fn icns(img: &DynamicImage) -> Res<Vec<u8>> {
    let side = img.width().max(img.height());
    let mut square = RgbaImage::new(side, side);
    image::imageops::overlay(&mut square, &img.to_rgba8(), ((side - img.width()) / 2) as i64, ((side - img.height()) / 2) as i64);
    let square = DynamicImage::ImageRgba8(square);
    let mut body = vec![];
    for (code, n) in [(b"icp4", 16), (b"ic11", 32), (b"icp5", 32), (b"ic12", 64), (b"ic07", 128), (b"ic13", 256), (b"ic08", 256), (b"ic14", 512), (b"ic09", 512), (b"ic10", 1024)] {
        let mut png = Cursor::new(vec![]);
        fit(&square, n, n).to_rgba8().write_to(&mut png, ImageFormat::Png).map_err(|e| e.to_string())?;
        let png = png.into_inner();
        body.extend(code);
        body.extend((png.len() as u32 + 8).to_be_bytes());
        body.extend(png);
    }
    let mut out = b"icns".to_vec();
    out.extend((body.len() as u32 + 8).to_be_bytes());
    out.extend(body);
    Ok(out)
}

/* ───────── splitting ───────── */

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Slices {
    /// how many, or how wide each one is
    pub count: u32,
    pub wide: Option<u32>,
    /// fill up the last one, or cut the sides so that all are equal
    pub pad: bool,
}
impl Slices {
    /// Where every slice begins, and how wide each one is.
    pub fn plan(&self, w: u32) -> (Vec<i64>, u32) {
        let (n, tile) = match self.wide {
            Some(t) => {
                let t = t.clamp(1, w);
                (if self.pad { w.div_ceil(t) } else { w / t }, t)
            }
            None => {
                let n = self.count.clamp(1, w);
                (n, if self.pad { w.div_ceil(n) } else { w / n })
            }
        };
        let off = if self.pad { 0 } else { (w - n * tile) / 2 };
        ((0..n).map(|i| (off + i * tile) as i64).collect(), tile)
    }
}
pub fn slice(img: &DynamicImage, s: &Slices) -> Vec<DynamicImage> {
    let (at, tile) = s.plan(img.width());
    at.into_iter()
        .map(|x| {
            let mut out = RgbaImage::new(tile, img.height());
            let w = tile.min((img.width() as i64 - x).max(0) as u32);
            if w > 0 {
                image::imageops::replace(&mut out, &img.crop_imm(x as u32, 0, w, img.height()).to_rgba8(), 0, 0);
            }
            DynamicImage::ImageRgba8(out)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn photo(w: u32, h: u32) -> DynamicImage {
        DynamicImage::ImageRgba8(RgbaImage::from_fn(w, h, |x, y| Rgba([(x * 7) as u8, (y * 5) as u8, 90, 255])))
    }

    #[test]
    fn phone_photos_stand_up() {
        let b = |name: &[u8; 4], parts: &[&[u8]]| {
            let d = parts.concat();
            [&(d.len() as u32 + 8).to_be_bytes()[..], name, &d].concat()
        };
        let file = |irot: u8, imir: Option<u8>| {
            let mut ipco = vec![b(b"ispe", &[&[0; 12]]), b(b"irot", &[&[irot]])];
            ipco.extend(imir.map(|m| b(b"imir", &[&[m]])));
            let of_main: &[u8] = if imir.is_some() { &[0, 7, 3, 1, 0x82, 0x83] } else { &[0, 7, 2, 1, 0x82] };
            // a tile comes first; it has no turn of its own
            let ipma = b(b"ipma", &[&[0; 4], &[0, 0, 0, 2], &[0, 1, 1, 1], of_main]);
            let iprp = b(b"iprp", &[&b(b"ipco", &ipco.iter().map(|v| &v[..]).collect::<Vec<_>>()), &ipma]);
            [b(b"ftyp", &[b"heic"]), b(b"meta", &[&[0; 4], &b(b"pitm", &[&[0, 0, 0, 0, 0, 7]]), &iprp]), b(b"mdat", &[&[1; 50]])].concat()
        };
        assert_eq!(heif_turns(&file(3, None)), Some(vec![Orientation::Rotate90]));
        assert_eq!(heif_turns(&file(0, Some(1))), Some(vec![Orientation::NoTransforms, Orientation::FlipHorizontal]));
        assert_eq!(heif_turns(b"not such a file at all"), None);
        // cut off or damaged anywhere, it is never more than unread
        let f = file(1, Some(0));
        for i in 0..f.len() {
            heif_turns(&f[..i]);
            let mut g = f.clone();
            g[i] = 0xff;
            heif_turns(&g);
        }
    }

    /// What lies hidden in the clear parts must not come out as a dark edge.
    #[test]
    fn clear_edges_stay_clean() {
        let img = DynamicImage::ImageRgba8(RgbaImage::from_fn(90, 90, |x, _| if x < 47 { image::Rgba([255, 255, 255, 255]) } else { image::Rgba([0, 0, 0, 0]) }));
        let small = shrink(img, 30).to_rgba8();
        assert!(small.pixels().filter(|p| p[3] > 20).all(|p| p[0] > 250), "{:?}", small.get_pixel(15, 5));
    }

    #[test]
    fn every_format_can_be_read_again() {
        for &f in Format::all() {
            let (data, ext) = encode(&photo(64, 48), f, 80).unwrap();
            if f == Format::Icns {
                assert_eq!(u32::from_be_bytes(data[4..8].try_into().unwrap()) as usize, data.len());
                continue;
            }
            let d = tempfile::tempdir().unwrap();
            let p = d.path().join(format!("a.{ext}"));
            std::fs::write(&p, data).unwrap();
            let back = decode(&p).unwrap();
            assert_eq!(back.dimensions(), (64, 48), "{f:?}");
        }
    }

    #[test]
    fn clear_parts_become_white_only_where_they_must() {
        let clear = DynamicImage::ImageRgba8(RgbaImage::new(8, 8));
        let (j, ext) = encode(&clear, Format::Jpeg, 90).unwrap();
        assert_eq!(ext, "jpg");
        assert!(image::load_from_memory(&j).unwrap().get_pixel(3, 3)[0] > 250);
        for f in [Format::Auto, Format::WebP, Format::Png] {
            let (d, _) = encode(&clear, f, 90).unwrap();
            assert_eq!(image::load_from_memory(&d).unwrap().get_pixel(3, 3)[3], 0);
        }
        assert_eq!(encode(&photo(8, 8), Format::Auto, 90).unwrap().1, "jpg");
    }

    #[test]
    fn slices_cover_the_picture() {
        let i = photo(10, 4);
        let pad = slice(&i, &Slices { count: 3, wide: None, pad: true });
        assert_eq!(pad.iter().map(|s| s.width()).collect::<Vec<_>>(), [4, 4, 4]);
        assert_eq!(pad[2].get_pixel(1, 0), i.get_pixel(9, 0));
        assert_eq!(pad[2].get_pixel(2, 0)[3], 0);
        let cut = slice(&i, &Slices { count: 3, wide: None, pad: false });
        assert_eq!(cut.iter().map(|s| s.width()).collect::<Vec<_>>(), [3, 3, 3]);
        assert_eq!(slice(&i, &Slices { count: 1, wide: Some(4), pad: true }).len(), 3);
        assert_eq!(slice(&i, &Slices { count: 1, wide: Some(4), pad: false }).len(), 2);
        // more slices than fit: the last ones are empty, and nothing breaks
        assert_eq!(slice(&i, &Slices { count: 7, wide: None, pad: true }).len(), 7);
    }

    #[test]
    fn animations_are_refused() {
        let mut out = vec![];
        {
            let mut e = image::codecs::gif::GifEncoder::new(&mut out);
            for _ in 0..2 {
                e.encode_frame(image::Frame::new(photo(8, 8).to_rgba8())).unwrap();
            }
        }
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.gif");
        std::fs::write(&p, out).unwrap();
        assert!(decode(&p).unwrap_err().contains("Animated"));
    }

    #[test]
    fn drawings_are_sharp() {
        let s = br##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="10" height="10" fill="#f00"/></svg>"##;
        assert_eq!(svg(s, 200).unwrap().dimensions(), (200, 100));
        let big = svg(s, 0).unwrap();
        assert_eq!(big.dimensions(), (4096, 2048));
        assert_eq!((big.get_pixel(100, 100)[0], big.get_pixel(4000, 100)[3]), (255, 0));
    }

    #[test]
    fn wide_colours_become_srgb() {
        let p3 = moxcms::ColorProfile::new_display_p3().encode().unwrap();
        let i = DynamicImage::ImageRgb8(RgbImage::from_pixel(2, 2, image::Rgb([200, 100, 50])));
        let o = to_srgb(i, &p3);
        let p = o.get_pixel(0, 0);
        assert!(p[0] > 205 && p[2] < 45, "{p:?}");
        assert!(!o.color().has_alpha());
    }
}
