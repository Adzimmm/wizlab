//! Draws the icons of the app from the flask: `cargo run -p wizlab-engine --example icons -- app/assets/flask.svg pack/icon`
use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder, imageops::FilterType};
use wizlab_engine::{DynamicImage, images};

/// Apple's shape for an icon: 824 of 1024, round corners, a soft shadow. `full` fills the square, for Windows.
fn plate(flask: &str, full: bool) -> DynamicImage {
    let inner = &flask[flask.find('>').unwrap() + 1..flask.rfind("</svg>").unwrap()];
    let (at, side, round) = if full { (24, 976, 220) } else { (100, 824, 186) };
    let (fx, fs) = (at as f32 + side as f32 * 0.115, side as f32 * 0.77 / 512.0);
    let shape = format!(r#"x="{at}" y="{at}" width="{side}" height="{side}" rx="{round}""#);
    let lines: String = ["ff6655", "ffca3a", "62cb70", "43b9ff", "9885ff"].iter().enumerate().map(|(i, c)| {
        let y = at as f32 + side as f32 * (0.2 * i as f32);
        format!(r##"<rect x="{at}" y="{y}" width="{side}" height="{}" fill="#{c}"/>"##, side as f32 * 0.2 + 1.0)
    }).collect();
    let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">
<defs>
<clipPath id="plate"><rect {shape}/></clipPath>
<filter id="soft" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="90"/></filter>
<filter id="drop" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="14"/></filter>
<linearGradient id="night" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#34343c"/><stop offset="1" stop-color="#141418"/></linearGradient>
<linearGradient id="edge" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".55"/><stop offset=".4" stop-color="#fff" stop-opacity=".06"/><stop offset="1" stop-color="#fff" stop-opacity=".22"/></linearGradient>
</defs>
<rect {shape} transform="translate(0 12)" fill="#000" fill-opacity="{}" filter="url(#drop)"/>
<g clip-path="url(#plate)"><rect {shape} fill="url(#night)"/><g filter="url(#soft)" opacity=".42">{lines}</g></g>
<rect {shape} fill="none" stroke="url(#edge)" stroke-width="7"/>
<g transform="translate({fx} {fx}) scale({fs})">{inner}</g>
</svg>"##, if full { 0.0 } else { 0.32 });
    images::svg(svg.as_bytes(), 1024).expect("the icon can be drawn")
}

fn png(i: &DynamicImage, side: u32) -> Vec<u8> {
    let s = i.resize_exact(side, side, FilterType::Lanczos3).to_rgba8();
    let mut out = vec![];
    PngEncoder::new(&mut out).write_image(&s, side, side, ExtendedColorType::Rgba8).unwrap();
    out
}
/// The way Windows keeps small icons: rows from the bottom up, then a mask of one bit for every pixel.
fn dib(i: &DynamicImage, side: u32) -> Vec<u8> {
    let s = i.resize_exact(side, side, FilterType::Lanczos3).to_rgba8();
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
    let (mac, win) = (plate(&flask, false), plate(&flask, true));
    let at = |n: &str| format!("{}/{n}", a[2]);
    std::fs::write(at("WizLab.icns"), images::icns(&mac).unwrap()).unwrap();
    std::fs::write(at("icon.png"), png(&mac, 512)).unwrap();

    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 256];
    let all: Vec<Vec<u8>> = sizes.iter().map(|&s| if s == 256 { png(&win, s) } else { dib(&win, s) }).collect();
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
