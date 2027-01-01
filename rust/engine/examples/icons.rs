//! Draws the icons of the app from the flask: `cargo run -p wizlab-engine --example icons -- app/assets/flask.svg pack/icon`
use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
use wizlab_engine::{DynamicImage, images};

/// A flat plate with the flask on it. It has Apple's shape, 824 of 1024.
fn plate(flask: &str, edge: u32) -> DynamicImage {
    let inner = &flask[flask.find('>').unwrap() + 1..flask.rfind("</svg>").unwrap()];
    let (at, side, round) = (100, 824, 186);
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
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let flask = std::fs::read_to_string(&a[1]).expect("the flask");
    let at = |n: &str| format!("{}/{n}", a[2]);
    std::fs::write(at("WizLab.icns"), images::icns(&plate(&flask, 1024)).unwrap()).unwrap();
    std::fs::write(at("icon.png"), png(&plate(&flask, 512))).unwrap();
}
