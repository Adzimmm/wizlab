//! Draws the icons of the app from the flask: `cargo run -p wizlab-engine --example icons -- app/assets/flask.svg pack/icon`
use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
use wizlab_engine::{DynamicImage, images};

/// A flat plate with the flask on it. On a Mac it has Apple's shape, 824 of 1024; on Windows it fills the square.
fn plate(flask: &str, full: bool, edge: u32) -> DynamicImage {
    let inner = &flask[flask.find('>').unwrap() + 1..flask.rfind("</svg>").unwrap()];
    let (at, side, round) = if full { (24, 976, 220) } else { (100, 824, 186) };
    let (from, scale) = (at as f32 + side as f32 * 0.1, side as f32 * 0.8 / 512.0);
    let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">
<rect x="{at}" y="{at}" width="{side}" height="{side}" rx="{round}" fill="#1c1c1e"/>
<g transform="translate({from} {from}) scale({scale})">{inner}</g>
</svg>"##);
    images::svg(svg.as_bytes(), edge).expect("the icon can be drawn")
}

fn png(i: &DynamicImage) -> Vec<u8> {
    let (s, side) = (i.to_rgba8(), i.width());
    let mut out = vec![];
    PngEncoder::new(&mut out).write_image(&s, side, side, ExtendedColorType::Rgba8).unwrap();
    out
}
/// The way Windows keeps small icons: rows from the bottom up, then a mask of one bit for every pixel.
fn dib(i: &DynamicImage) -> Vec<u8> {
    let (s, side) = (i.to_rgba8(), i.width());
    let mut out = vec![];
    for v in [40, side, side * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
        out.extend(v.to_le_bytes());
    }
    for y in (0..side).rev() {
        (0..side).for_each(|x| { let p = s.get_pixel(x, y).0; out.extend([p[2], p[1], p[0], p[3]]); });
    }
    out.resize(out.len() + (side.div_ceil(32) * 4 * side) as usize, 0);
    out
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let flask = std::fs::read_to_string(&a[1]).expect("the flask");
    let at = |n: &str| format!("{}/{n}", a[2]);
    std::fs::write(at("WizLab.icns"), images::icns(&plate(&flask, false, 1024)).unwrap()).unwrap();
    std::fs::write(at("icon.png"), png(&plate(&flask, false, 512))).unwrap();

    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 256];
    let all: Vec<Vec<u8>> = sizes.iter().map(|&s| { let i = plate(&flask, true, s); if s == 256 { png(&i) } else { dib(&i) } }).collect();
    let mut ico: Vec<u8> = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut from = 6 + 16 * sizes.len() as u32;
    for (s, d) in sizes.iter().zip(&all) {
        ico.extend([*s as u8, *s as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((d.len() as u32).to_le_bytes());
        ico.extend(from.to_le_bytes());
        from += d.len() as u32;
    }
    all.iter().for_each(|d| ico.extend(d));
    std::fs::write(at("WizLab.ico"), ico).unwrap();
}
