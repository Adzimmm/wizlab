//! Takes out what a photo tells about the person: where it was taken, with which phone, and when.
//! JPEG, PNG and WebP keep every pixel as it was; only the notes beside the picture go.

use crate::files::*;
use crate::images::{Format, decode, encode};
use std::path::Path;

/// What a photo gives away.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Found {
    /// latitude and longitude
    pub place: Option<(f64, f64)>,
    pub camera: Option<String>,
    pub taken: Option<String>,
    /// other notes: text, editing history, a second picture or a clip inside
    pub more: bool,
}
impl Found {
    pub fn any(&self) -> bool {
        self.place.is_some() || self.camera.is_some() || self.taken.is_some() || self.more
    }
    pub fn words(&self) -> String {
        let mut w = vec![];
        if let Some((a, b)) = self.place {
            w.push(format!("GPS {a:.4}, {b:.4}"));
        }
        w.extend(self.camera.clone());
        w.extend(self.taken.clone());
        if w.is_empty() && self.more {
            w.push("Hidden notes".into());
        }
        if w.is_empty() { "Nothing private found".into() } else { w.join(" · ") }
    }
}

pub fn look(p: &Path) -> Res<Found> {
    let d = std::fs::read(p).map_err(|e| format!("The file could not be read: {e}"))?;
    Ok(match split(&d) {
        Some((_, f)) => f,
        // TIFF and camera RAW are notes from the first byte; HEIC and others hold theirs somewhere inside
        None => {
            let at = if d.starts_with(b"II") || d.starts_with(b"MM") { Some(0) } else { d.windows(6).position(|w| w == b"Exif\0\0").map(|i| i + 6) };
            let mut f = at.map(|i| exif(&d[i..]).0).unwrap_or_default();
            f.more |= at.is_some();
            f
        }
    })
}

/// A copy of the file without its notes, and its extension.
pub fn clean(p: &Path) -> Res<(Vec<u8>, String, Found)> {
    let d = std::fs::read(p).map_err(|e| format!("The file could not be read: {e}"))?;
    if let Some((out, found)) = split(&d) {
        // never hand out a file that still says something, or cannot be opened
        if split(&out).is_none_or(|(_, f)| f.any()) || image::load_from_memory(&out).is_err() {
            return Err("This photo could not be cleaned safely, so no copy was made.".into());
        }
        let ext = p.extension().unwrap_or_default().to_string_lossy().into_owned();
        return Ok((out, ext, found));
    }
    // other kinds are written anew, which leaves everything but the picture behind
    let found = look(p)?;
    let f = Format::of(p);
    let (data, ext) = encode(&decode(p)?, if f == Format::Heic { Format::Jpeg } else { f }, 95)?;
    Ok((data, ext.into(), found))
}

/// The file without its notes, and what they said. `None` for kinds that have to be written anew.
fn split(d: &[u8]) -> Option<(Vec<u8>, Found)> {
    if d.starts_with(&[0xff, 0xd8, 0xff]) {
        jpeg(d)
    } else if d.starts_with(b"\x89PNG\r\n\x1a\n") {
        png(d)
    } else if d.len() > 12 && &d[..4] == b"RIFF" && &d[8..12] == b"WEBP" {
        webp(d)
    } else {
        None
    }
}

fn jpeg(d: &[u8]) -> Option<(Vec<u8>, Found)> {
    let mut out = vec![0xff, 0xd8];
    let mut f = Found::default();
    let mut i = 2;
    loop {
        while *d.get(i)? == 0xff && *d.get(i + 1)? == 0xff {
            i += 1;
        }
        if *d.get(i)? != 0xff {
            return None;
        }
        let m = *d.get(i + 1)?;
        if m == 0xd9 {
            break;
        }
        let n = u16::from_be_bytes([*d.get(i + 2)?, *d.get(i + 3)?]) as usize;
        let part = d.get(i..i + 2 + n)?;
        let body = part.get(4..)?;
        i += 2 + n;
        match m {
            0xe1 if body.starts_with(b"Exif\0\0") => {
                let (g, turn) = exif(&body[6..]);
                f.place = f.place.or(g.place);
                f.camera = f.camera.or(g.camera);
                f.taken = f.taken.or(g.taken);
                f.more |= g.more;
                // which way is up has to stay, or the photo lies on its side
                if turn > 1 {
                    out.extend(b"\xff\xe1\x00\x22Exif\0\0MM\x00\x2a\x00\x00\x00\x08\x00\x01\x01\x12\x00\x03\x00\x00\x00\x01\x00");
                    out.extend([turn, 0, 0, 0, 0, 0, 0]);
                }
            }
            // colours and the plain header stay
            0xe0 if body.starts_with(b"JFIF\0") => out.extend(part),
            0xe2 if body.starts_with(b"ICC_PROFILE\0") => out.extend(part),
            0xee if body.starts_with(b"Adobe") => out.extend(part),
            0xe0..=0xef | 0xfe => f.more = true,
            0xda => {
                // the picture itself, and the next parts of it in files that load in steps
                out.extend(part);
                let from = i;
                while !(*d.get(i)? == 0xff && !matches!(*d.get(i + 1)?, 0 | 0xd0..=0xd7 | 0xff)) {
                    i += 1;
                }
                out.extend(&d[from..i]);
            }
            _ => out.extend(part),
        }
    }
    // phones hide a clip or a second picture, with notes of its own, behind the end
    f.more |= d[i + 2..].iter().any(|&b| b != 0);
    out.extend([0xff, 0xd9]);
    Some((out, f))
}

fn png(d: &[u8]) -> Option<(Vec<u8>, Found)> {
    let mut out = d[..8].to_vec();
    let mut f = Found::default();
    let mut i = 8;
    loop {
        let n = u32::from_be_bytes(d.get(i..i + 4)?.try_into().ok()?) as usize;
        let part = d.get(i..i.checked_add(n)?.checked_add(12)?)?;
        let kind = &part[4..8];
        i += n + 12;
        match kind {
            b"eXIf" => {
                // PNG viewers ignore the turn, so nothing has to stay
                f = exif(&part[8..8 + n]).0;
                f.more = true;
            }
            b"tEXt" | b"zTXt" | b"iTXt" | b"tIME" => f.more = true,
            // what is needed to show the picture; anything unknown goes
            b"IHDR" | b"PLTE" | b"IDAT" | b"tRNS" | b"gAMA" | b"cHRM" | b"sRGB" | b"iCCP" | b"cICP" | b"sBIT" | b"bKGD" | b"pHYs" | b"acTL" | b"fcTL" | b"fdAT" => out.extend(part),
            b"IEND" => {
                out.extend(part);
                f.more |= i < d.len();
                return Some((out, f));
            }
            _ => f.more = true,
        }
    }
}

fn webp(d: &[u8]) -> Option<(Vec<u8>, Found)> {
    let mut out = d[..12].to_vec();
    let mut f = Found::default();
    let mut i = 12;
    while i + 8 <= d.len() {
        let n = u32::from_le_bytes(d[i + 4..i + 8].try_into().ok()?) as usize;
        let body = d.get(i + 8..(i + 8).checked_add(n)?)?;
        let kind = &d[i..i + 4];
        match kind {
            b"EXIF" => {
                let g = exif(body.strip_prefix(b"Exif\0\0").unwrap_or(body)).0;
                (f.place, f.camera, f.taken, f.more) = (g.place, g.camera, g.taken, true);
            }
            b"VP8X" | b"VP8 " | b"VP8L" | b"ALPH" | b"ANIM" | b"ANMF" | b"ICCP" => {
                let at = out.len();
                out.extend(&d[i..i + 8 + n]);
                if kind == b"VP8X" {
                    out[at + 8] &= !0b1100; // it no longer says that notes follow
                }
                if n % 2 == 1 {
                    out.push(0);
                }
            }
            _ => f.more = true,
        }
        i += 8 + n + n % 2;
    }
    let n = (out.len() as u32 - 8).to_le_bytes();
    out[4..8].copy_from_slice(&n);
    Some((out, f))
}

/// Reads the notes of a camera: what they give away, and which way is up.
fn exif(d: &[u8]) -> (Found, u8) {
    let be = d.starts_with(b"MM");
    let num = |at: usize, n: usize| -> Option<usize> {
        let b = d.get(at..at.checked_add(n)?)?;
        Some(b.iter().enumerate().fold(0, |v, (i, &x)| v | (x as usize) << (8 * if be { n - 1 - i } else { i })))
    };
    // tag, count, and where its value is
    let list = |at: usize| -> Vec<(usize, usize, usize)> {
        (0..num(at, 2).unwrap_or(0).min(400))
            .filter_map(|i| {
                let e = at + 2 + i * 12;
                let (tag, kind, n) = (num(e, 2)?, num(e + 2, 2)?, num(e + 4, 4)?);
                let each = match kind { 1 | 2 | 6 | 7 => 1, 3 | 8 => 2, 5 | 10 | 12 => 8, _ => 4 };
                Some((tag, n, if n.checked_mul(each)? > 4 { num(e + 8, 4)? } else { e + 8 }))
            })
            .collect()
    };
    let text = |at: usize, n: usize| -> Option<String> {
        let s = String::from_utf8_lossy(d.get(at..at.checked_add(n)?)?).trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_string();
        (!s.is_empty()).then_some(s)
    };
    let mut f = Found::default();
    let mut turn = 1;
    let Some(first) = num(4, 4) else { return (f, 1) };
    let (mut make, mut model) = (None, None);
    for (tag, n, at) in list(first) {
        match tag {
            0x112 => turn = num(at, 2).filter(|t| (1..=8).contains(t)).unwrap_or(1) as u8,
            0x10f => make = text(at, n),
            0x110 => model = text(at, n),
            0x132 => f.taken = text(at, n),
            0x8769 => {
                f.more = true;
                if let Some(e) = num(at, 4) {
                    f.taken = list(e).into_iter().find(|e| e.0 == 0x9003).and_then(|(_, n, at)| text(at, n)).or(f.taken.take());
                }
            }
            0x8825 => {
                f.more = true;
                let Some(e) = num(at, 4) else { continue };
                let g = list(e);
                let deg = |tag: usize, side: usize, minus: u8| -> Option<f64> {
                    let (_, _, at) = *g.iter().find(|e| e.0 == tag)?;
                    let part = |i: usize| -> Option<f64> { Some(num(at + i * 8, 4)? as f64 / num(at + i * 8 + 4, 4).filter(|&v| v > 0)? as f64) };
                    let v = part(0)? + part(1).unwrap_or(0.0) / 60.0 + part(2).unwrap_or(0.0) / 3600.0;
                    let neg = g.iter().find(|e| e.0 == side).and_then(|e| d.get(e.2)) == Some(&minus);
                    Some(if neg { -v } else { v })
                };
                f.place = deg(2, 1, b'S').zip(deg(4, 3, b'W'));
            }
            // size, colours and the like say nothing about anybody
            0x100..=0x103 | 0x106 | 0x111 | 0x115..=0x11c | 0x128 | 0x152 | 0x153 | 0x213 => {}
            _ => f.more = true,
        }
    }
    f.camera = match (make, model) {
        (Some(a), Some(b)) if !b.to_lowercase().starts_with(&a.to_lowercase()) => Some(format!("{a} {b}")),
        (a, b) => b.or(a),
    };
    (f, turn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, GenericImageView, Rgb, RgbImage};

    /// Notes like a phone writes them: make, model, turn, place.
    fn notes(turn: u8) -> Vec<u8> {
        let mut d = b"MM\x00\x2a\x00\x00\x00\x08\x00\x04".to_vec();
        let end = 10 + 4 * 12 + 4;
        let gps = end + 12;
        let mut tag = |t: u16, k: u16, n: u32, v: [u8; 4]| { d.extend(t.to_be_bytes()); d.extend(k.to_be_bytes()); d.extend(n.to_be_bytes()); d.extend(v) };
        tag(0x10f, 2, 6, (end as u32).to_be_bytes());
        tag(0x110, 2, 4, *b"X1a\0");
        tag(0x112, 3, 1, [0, turn, 0, 0]);
        tag(0x8825, 4, 1, (gps as u32).to_be_bytes());
        d.extend([0; 4]);
        d.extend(b"Apple\0");
        d.resize(gps, 0);
        d.extend(4u16.to_be_bytes());
        let data = gps + 2 + 48 + 4;
        let mut tag = |t: u16, k: u16, n: u32, v: [u8; 4]| { d.extend(t.to_be_bytes()); d.extend(k.to_be_bytes()); d.extend(n.to_be_bytes()); d.extend(v) };
        tag(1, 2, 2, *b"N\0\0\0");
        tag(2, 5, 3, (data as u32).to_be_bytes());
        tag(3, 2, 2, *b"E\0\0\0");
        tag(4, 5, 3, (data as u32 + 24).to_be_bytes());
        d.extend([0; 4]);
        for v in [3u32, 8, 24, 101, 41, 12] {
            d.extend(v.to_be_bytes());
            d.extend(1u32.to_be_bytes());
        }
        d
    }
    fn picture() -> DynamicImage {
        DynamicImage::ImageRgb8(RgbImage::from_fn(40, 20, |x, y| Rgb([(x * 6) as u8, (y * 12) as u8, 99])))
    }
    fn check(name: &str, dirty: Vec<u8>, same_way_up: (u32, u32)) {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join(name);
        std::fs::write(&p, &dirty).unwrap();
        let f = look(&p).unwrap();
        let (a, b) = f.place.unwrap();
        assert!((a - 3.14).abs() < 1e-6 && (b - 101.686666).abs() < 1e-5, "{f:?}");
        assert_eq!(f.camera.as_deref(), Some("Apple X1a"));
        let (out, ext, _) = clean(&p).unwrap();
        assert!(!out.windows(5).any(|w| w == b"Apple") && !out.windows(3).any(|w| w == b"X1a"));
        let q = d.path().join(format!("clean.{ext}"));
        std::fs::write(&q, &out).unwrap();
        assert!(!look(&q).unwrap().any());
        // every pixel as it was, the same way up
        let (x, y) = (decode(&p).unwrap(), decode(&q).unwrap());
        assert_eq!(x.dimensions(), same_way_up, "{name}");
        assert_eq!(x.to_rgb8(), y.to_rgb8(), "{name}");
        assert_eq!(std::fs::read(&p).unwrap(), dirty);
    }

    #[test]
    fn jpeg_png_and_webp() {
        let j = encode(&picture(), Format::Jpeg, 90).unwrap().0;
        for turn in [1, 6] {
            let n = notes(turn);
            let mut d = j[..2].to_vec();
            d.extend([0xff, 0xe1]);
            d.extend((n.len() as u16 + 8).to_be_bytes());
            d.extend(b"Exif\0\0");
            d.extend(&n);
            d.extend(b"\xff\xfe\x00\x08Apple!");
            d.extend(&j[2..]);
            d.extend(b"ftypmp4 a clip with Apple in it");
            check("a.jpg", d, if turn == 6 { (20, 40) } else { (40, 20) });
        }

        let p = encode(&picture(), Format::Png, 90).unwrap().0;
        let n = notes(1);
        let mut d = p[..33].to_vec();
        d.extend((n.len() as u32).to_be_bytes());
        let mut c = b"eXIf".to_vec();
        c.extend(&n);
        d.extend(&c);
        d.extend(crc(&c).to_be_bytes());
        d.extend(&p[33..]);
        check("a.png", d, (40, 20));

        let w = encode(&picture(), Format::WebP, 90).unwrap().0;
        let mut d = b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\x08\0\0\0\x27\0\0\x13\0\0".to_vec();
        d.extend(&w[12..]);
        d.extend(b"EXIF");
        d.extend((n.len() as u32).to_le_bytes());
        d.extend(&n);
        let size = (d.len() as u32 - 8).to_le_bytes();
        d[4..8].copy_from_slice(&size);
        check("a.webp", d, (40, 20));
    }
    fn crc(d: &[u8]) -> u32 {
        !d.iter().fold(!0u32, |c, &b| (0..8).fold(c ^ b as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 }))
    }

    #[test]
    fn broken_notes_do_no_harm() {
        let n = notes(6);
        for cut in 0..n.len() {
            exif(&n[..cut]);
        }
        let j = encode(&picture(), Format::Jpeg, 90).unwrap().0;
        for cut in 0..j.len().min(700) {
            split(&j[..cut]);
        }
        let mut wild = n.clone();
        for i in 8..wild.len() {
            wild[i] = 0xff;
            exif(&wild);
        }
    }
}
