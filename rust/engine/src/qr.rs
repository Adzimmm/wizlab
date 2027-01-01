//! QR codes for a link, a WiFi network or a WhatsApp chat, with a logo in the middle. Made here; nothing is sent anywhere.

use crate::files::Res;
use crate::images::{decode_at, shrink};
use image::{DynamicImage, Rgba, RgbaImage, imageops};
use qrcode::{Color, EcLevel, QrCode};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum What {
    Link(String),
    /// name, password (empty for an open network), hidden
    Wifi(String, String, bool),
    /// number, message
    WhatsApp(String, String),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Qr {
    pub what: What,
    pub logo: Option<PathBuf>,
    /// colour of the squares
    pub ink: [u8; 3],
    /// round dots instead of squares
    pub round: bool,
}

impl What {
    /// What is written in the code.
    pub fn text(&self) -> Res<String> {
        match self {
            What::Link(s) => {
                let s = s.trim();
                if s.is_empty() {
                    return Err("Type or paste a link.".into());
                }
                // phones open a link only when it begins like one
                Ok(if s.contains("://") || s.starts_with("mailto:") || s.starts_with("tel:") || s.contains(char::is_whitespace) || !s.contains('.') { s.into() } else { format!("https://{s}") })
            }
            What::Wifi(name, pass, hidden) => {
                if name.trim().is_empty() {
                    return Err("Type the name of the WiFi network.".into());
                }
                if !pass.is_empty() && pass.len() < 8 {
                    return Err("A WiFi password has at least 8 characters.".into());
                }
                let esc = |s: &str| s.chars().flat_map(|c| if "\\;,:\"".contains(c) { vec!['\\', c] } else { vec![c] }).collect::<String>();
                let kind = if pass.is_empty() { "nopass" } else { "WPA" };
                Ok(format!("WIFI:T:{kind};S:{};P:{};{};", esc(name), esc(pass), if *hidden { "H:true;" } else { "" }))
            }
            What::WhatsApp(n, text) => {
                let n = number(n)?;
                let t: String = text.trim().bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
                Ok(if t.is_empty() { format!("https://wa.me/{n}") } else { format!("https://wa.me/{n}?text={t}") })
            }
        }
    }
}

/// A number the way WhatsApp wants it: with the country and without signs. One that begins with 0 is from Malaysia.
pub fn number(s: &str) -> Res<String> {
    let d: String = s.chars().filter(char::is_ascii_digit).collect();
    let d = if let Some(r) = d.strip_prefix("00") { r.to_string() } else if d.starts_with('0') { format!("6{d}") } else { d };
    if (8..=15).contains(&d.len()) { Ok(d) } else { Err("Type the phone number, such as 012-345 6789 or +65 8123 4567.".into()) }
}

fn code(q: &Qr) -> Res<QrCode> {
    // a logo covers part of the code, so more of it is repeated
    QrCode::with_error_correction_level(q.what.text()?, if q.logo.is_some() { EcLevel::H } else { EcLevel::M }).map_err(|_| "This is too long for a QR code.".into())
}
const QUIET: usize = 4;
/// How much of the width a logo takes.
const LOGO: f32 = 0.2;

/// Draws the code about `side` pixels wide, and reads it back: one that cannot be scanned is never given out.
pub fn draw(q: &Qr, side: u32) -> Res<DynamicImage> {
    let c = code(q)?;
    let n = c.width();
    let px = (side as usize / (n + 2 * QUIET)).max(4);
    let all = ((n + 2 * QUIET) * px) as u32;
    let mut img = RgbaImage::from_pixel(all, all, Rgba([255; 4]));
    let ink = Rgba([q.ink[0], q.ink[1], q.ink[2], 255]);
    let on = |x: i32, y: i32| x >= 0 && y >= 0 && (x as usize) < n && (y as usize) < n && c[(x as usize, y as usize)] == Color::Dark;
    let eye = |x: usize, y: usize| (x < 7 || x >= n - 7) && y < 7 || x < 7 && y >= n - 7;
    for y in 0..n {
        for x in 0..n {
            if !on(x as i32, y as i32) {
                continue;
            }
            let dot = q.round && !eye(x, y);
            let (x0, y0) = (((x + QUIET) * px) as u32, ((y + QUIET) * px) as u32);
            for j in 0..px as u32 {
                for i in 0..px as u32 {
                    let d = ((i as f32 + 0.5 - px as f32 / 2.0).powi(2) + (j as f32 + 0.5 - px as f32 / 2.0).powi(2)).sqrt();
                    let a = if dot { (px as f32 * 0.47 - d + 0.5).clamp(0.0, 1.0) } else { 1.0 };
                    if a > 0.0 {
                        let m = |k: usize| (255.0 + (ink[k] as f32 - 255.0) * a) as u8;
                        img.put_pixel(x0 + i, y0 + j, Rgba([m(0), m(1), m(2), 255]));
                    }
                }
            }
        }
    }
    if let Some(p) = &q.logo {
        let w = (n as f32 * px as f32 * LOGO) as u32;
        let l = decode_at(p, w.max(64)).map_err(|e| format!("The logo cannot be used. {e}"))?;
        let l = if l.width().max(l.height()) > w { shrink(l, w) } else { l.resize(w, w, imageops::FilterType::CatmullRom) }.to_rgba8();
        // a white plate with round corners keeps the squares away from the logo
        let plate = w as f32 / 2.0 + px as f32;
        let (mid, r) = (all as f32 / 2.0, plate * 0.35);
        for y in (mid - plate) as u32..(mid + plate).ceil() as u32 {
            for x in (mid - plate) as u32..(mid + plate).ceil() as u32 {
                let (dx, dy) = (((x as f32 + 0.5 - mid).abs() - plate + r).max(0.0), ((y as f32 + 0.5 - mid).abs() - plate + r).max(0.0));
                if dx.hypot(dy) <= r {
                    img.put_pixel(x, y, Rgba([255; 4]));
                }
            }
        }
        imageops::overlay(&mut img, &l, ((all - l.width()) / 2) as i64, ((all - l.height()) / 2) as i64);
    }
    let out = DynamicImage::ImageRgba8(img);
    if read(&out).as_deref() != Some(q.what.text()?.as_str()) {
        return Err("This code could not be scanned. Choose a darker colour or a simpler logo.".into());
    }
    Ok(DynamicImage::ImageRgb8(out.to_rgb8()))
}

/// What a phone would read.
pub fn read(img: &DynamicImage) -> Option<String> {
    let g = shrink(img.clone(), 700).to_luma8();
    let mut p = rqrr::PreparedImage::prepare_from_greyscale(g.width() as usize, g.height() as usize, |x, y| g.get_pixel(x as u32, y as u32)[0]);
    p.detect_grids().first()?.decode().ok().map(|r| r.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn qr(what: What) -> Qr {
        Qr { what, logo: None, ink: [20, 20, 30], round: false }
    }

    #[test]
    fn what_they_say() {
        let t = |w: What| w.text().unwrap();
        assert_eq!(t(What::Link(" kedai.my/raya ".into())), "https://kedai.my/raya");
        assert_eq!(t(What::Link("http://a.b".into())), "http://a.b");
        assert_eq!(t(What::Wifi("Rumah; Kita".into(), r#"a:b\c"d,"#.into(), false)), r#"WIFI:T:WPA;S:Rumah\; Kita;P:a\:b\\c\"d\,;;"#);
        assert_eq!(t(What::Wifi("Kafe".into(), String::new(), true)), "WIFI:T:nopass;S:Kafe;P:;H:true;;");
        assert_eq!(t(What::WhatsApp("012-345 6789".into(), "Hai, nak order 1 & 2".into())), "https://wa.me/60123456789?text=Hai%2C%20nak%20order%201%20%26%202");
        assert_eq!(t(What::WhatsApp("+65 8123 4567".into(), " ".into())), "https://wa.me/6581234567");
        for bad in [What::Link(" ".into()), What::Wifi("".into(), "".into(), false), What::Wifi("a".into(), "short".into(), false), What::WhatsApp("12".into(), "".into())] {
            assert!(bad.text().is_err());
        }
    }

    #[test]
    fn they_can_be_scanned() {
        let d = tempfile::tempdir().unwrap();
        let logo = d.path().join("l.png");
        RgbaImage::from_fn(300, 200, |x, y| if (x / 20 + y / 20) % 2 == 0 { Rgba([0, 0, 0, 255]) } else { Rgba([255, 80, 60, 255]) }).save(&logo).unwrap();
        for what in [What::Link("https://github.com/Adzimmm/wizlab".into()), What::Wifi("Rumah Kita".into(), "rahsia 1234".into(), false), What::WhatsApp("0123456789".into(), "Salam, saya berminat dengan produk ini. Masih ada lagi tak?".into())] {
            for round in [false, true] {
                for logo in [None, Some(logo.clone())] {
                    let q = Qr { round, logo, ink: [40, 70, 190], ..qr(what.clone()) };
                    let i = draw(&q, 1024).unwrap();
                    assert!(i.width() > 800 && i.width() <= 1024);
                }
            }
        }
        // too pale to be read
        assert!(draw(&Qr { ink: [250, 250, 240], ..qr(What::Link("a.my".into())) }, 600).is_err());
        assert!(draw(&qr(What::Link("x".repeat(5000))), 600).is_err());
    }
}
