//! Colors: codes, names, ramps, harmonies, contrast, and the colors of a picture. It is the engine of ColorStudio, by the
//! same author, in Rust; `tests/color.json` holds answers of the original, and both have to agree.

use std::collections::HashMap;
use std::sync::OnceLock;

/// An opaque sRGB color.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, PartialOrd, Ord)]
pub struct Hex(pub [u8; 3]);
impl Hex {
    pub const WHITE: Hex = Hex([255; 3]);
    pub const BLACK: Hex = Hex([0; 3]);
    pub const fn of(v: u32) -> Hex {
        Hex([(v >> 16) as u8, (v >> 8) as u8, v as u8])
    }
    pub fn num(self) -> u32 {
        (self.0[0] as u32) << 16 | (self.0[1] as u32) << 8 | self.0[2] as u32
    }
    fn part(self) -> [f64; 3] {
        self.0.map(|v| v as f64 / 255.0)
    }
}
impl std::fmt::Display for Hex {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "#{:06X}", self.num())
    }
}
/// Halves go up; adding 0.5 and cutting would also lift what is a hair below a half.
fn round(v: f64) -> f64 {
    v.floor() + (v - v.floor() >= 0.5) as u8 as f64
}
fn from_rgb(c: [f64; 3]) -> Hex {
    Hex(c.map(|v| round(v.clamp(0.0, 1.0) * 255.0) as u8))
}

/* ───────── OKLab ───────── */

fn linear(v: f64) -> f64 {
    if v.abs() <= 0.04045 { v / 12.92 } else { v.signum() * ((v.abs() + 0.055) / 1.055).powf(2.4) }
}
fn lab_of(rgb: [f64; 3]) -> [f64; 3] {
    let [r, g, b] = rgb.map(linear);
    let l = (0.412221469470763 * r + 0.5363325372617348 * g + 0.0514459932675022 * b).cbrt();
    let m = (0.2119034958178252 * r + 0.6806995506452344 * g + 0.1073969535369406 * b).cbrt();
    let s = (0.0883024591900564 * r + 0.2817188391361215 * g + 0.6299787016738222 * b).cbrt();
    let light = 0.210454268309314 * l + 0.7936177747023054 * m - 0.0040720430116193 * s;
    if rgb[0] == rgb[1] && rgb[1] == rgb[2] {
        return [light, 0.0, 0.0];
    }
    [light, 1.9779985324311684 * l - 2.4285922420485799 * m + 0.450593709617411 * s, 0.0259040424655478 * l + 0.7827717124575296 * m - 0.8086757549230774 * s]
}
pub fn lab(c: Hex) -> [f64; 3] {
    lab_of(c.part())
}
fn lch_to_rgb(l: f64, c: f64, h: f64) -> [f64; 3] {
    let h = h.to_radians();
    let (a, b) = (c * h.cos(), c * h.sin());
    let x = (l + 0.3963377773761749 * a + 0.2158037573099136 * b).powi(3);
    let y = (l - 0.1055613458156586 * a - 0.0638541728258133 * b).powi(3);
    let z = (l - 0.0894841775298119 * a - 1.2914855480194092 * b).powi(3);
    [
        4.0767416360759574 * x - 3.3077115392580616 * y + 0.2309699031821044 * z,
        -1.2684379732850317 * x + 2.6097573492876887 * y - 0.3413193760026573 * z,
        -0.0041960761386756 * x - 0.7034186179359362 * y + 1.7076146940746117 * z,
    ]
    .map(|v: f64| if v.abs() > 0.0031308 { v.signum() * (1.055 * v.abs().powf(1.0 / 2.4) - 0.055) } else { v * 12.92 })
}

/// Lightness 0 to 1, strength (0 for grays), and hue in degrees.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lch {
    pub l: f64,
    pub c: f64,
    pub h: f64,
}
pub fn to_lch(c: Hex) -> Lch {
    let [l, a, b] = lab(c);
    Lch { l, c: (a * a + b * b).sqrt(), h: if a == 0.0 && b == 0.0 { 0.0 } else { b.atan2(a).to_degrees().rem_euclid(360.0) } }
}
/// Below this strength a hue is only rounding noise.
pub fn is_neutral(c: Hex) -> bool {
    to_lch(c).c < 0.005
}
/// A color that no screen can show loses strength, never lightness or hue.
pub fn from_lch(v: Lch) -> Hex {
    let fits = |c: f64| lch_to_rgb(v.l, c, v.h).iter().all(|v| (-1e-4..=1.0 + 1e-4).contains(v));
    let mut c = v.c;
    if !fits(c) {
        let (mut low, mut high) = (0.0, v.c);
        for _ in 0..20 {
            let mid = (low + high) / 2.0;
            if fits(mid) { low = mid } else { high = mid }
        }
        c = low;
    }
    from_rgb(lch_to_rgb(v.l, c, v.h))
}

/* ───────── the color wheel, and inks ───────── */

/// The place on the classic color wheel: degrees from red, then 0 to 100.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hsb {
    pub h: f64,
    pub s: f64,
    pub b: f64,
}
fn hue([r, g, b]: [f64; 3]) -> f64 {
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let d = hi - lo;
    if d == 0.0 {
        0.0
    } else if hi == r {
        ((g - b) / d + if g < b { 6.0 } else { 0.0 }) * 60.0
    } else if hi == g {
        ((b - r) / d + 2.0) * 60.0
    } else {
        ((r - g) / d + 4.0) * 60.0
    }
}
pub fn to_hsb(c: Hex) -> Hsb {
    let p = c.part();
    let (hi, lo) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
    Hsb { h: hue(p), s: if hi == 0.0 { 0.0 } else { (1.0 - lo / hi) * 100.0 }, b: hi * 100.0 }
}
/// The hue may also be below 0 or above 360.
pub fn from_hsb(p: Hsb) -> Hex {
    let (h, s, v) = ((p.h % 360.0 + 360.0) % 360.0, p.s / 100.0, p.b / 100.0);
    let f = ((h / 60.0) % 2.0 - 1.0).abs();
    let (x, lo) = (v * (1.0 - s * f), v * (1.0 - s));
    from_rgb(match (h / 60.0) as u8 { 0 => [v, x, lo], 1 => [x, v, lo], 2 => [lo, v, x], 3 => [lo, x, v], 4 => [x, lo, v], _ => [v, lo, x] })
}
/// Stays at the hue and strength of `last` where the color can have those too: a dark color rounds them away.
pub fn to_hsb_near(c: Hex, last: Hsb) -> Hsb {
    let own = to_hsb(c);
    let kept = Hsb { b: own.b, ..last };
    if from_hsb(kept).0.iter().zip(c.0).all(|(a, b)| a.abs_diff(b) <= 1) { kept } else { own }
}
/// The color at a place of the wheel, in warmer or cooler light: -100 to 100.
pub fn warmed(p: Hsb, warm: f64) -> Hex {
    let c = from_hsb(p);
    if warm == 0.0 {
        return c;
    }
    let (v, shift, to) = (to_lch(c), warm / 100.0 * 0.12, 65f64.to_radians());
    let h = v.h.to_radians();
    let (a, b) = (v.c * h.cos() + shift * to.cos(), v.c * h.sin() + shift * to.sin());
    from_lch(Lch { l: v.l, c: a.hypot(b), h: b.atan2(a).to_degrees().rem_euclid(360.0) })
}
/// Cyan, magenta, yellow and black, 0 to 100, without a profile of a printer: an estimate.
pub fn to_cmyk(c: Hex) -> [f64; 4] {
    let [r, g, b] = c.part();
    let hi = r.max(g).max(b);
    let ink = |v: f64| if hi == 0.0 { 0.0 } else { (1.0 - v / hi) * 100.0 };
    [ink(r), ink(g), ink(b), (1.0 - hi) * 100.0]
}
pub fn from_cmyk([c, m, y, k]: [f64; 4]) -> Hex {
    from_rgb([c, m, y].map(|v| (1.0 - v / 100.0) * (1.0 - k / 100.0)))
}

/* ───────── codes ───────── */

/// Cut to so many decimals, without zeros at the end; halves go up.
fn short(v: f64, digits: usize) -> String {
    let k = v * 10f64.powi(digits as i32);
    let half = k.fract() == 0.5 && (v * 1048576.0).fract() == 0.0;
    let v: f64 = if half { k.ceil() / 10f64.powi(digits as i32) } else { format!("{v:.digits$}").parse().unwrap_or(v) };
    (v + 0.0).to_string()
}
/// HEX, RGB, HSL, CMYK and OKLCH, exact enough to lead back to the same color, and the names that CSS has for it.
pub fn codes(c: Hex) -> Vec<(&'static str, String)> {
    let p = c.part();
    let (hi, lo) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
    let l = 0.5 * (hi + lo);
    let s = if hi == lo { 0.0 } else { (hi - lo) / (1.0 - (hi + lo - 1.0).abs()) };
    let turn = |v: f64, d| { let s = short(v, d); if s == "360" { "0".into() } else { s } };
    let (v, gray) = (to_lch(c), hi == lo);
    let mut out = vec![
        ("HEX", c.to_string()),
        ("RGB", format!("rgb({}, {}, {})", c.0[0], c.0[1], c.0[2])),
        ("HSL", format!("hsl({}, {}%, {}%)", turn(hue(p), 1), short(s * 100.0, 1), short(l * 100.0, 1))),
        ("CMYK", format!("cmyk({})", to_cmyk(c).map(|v| short(v, 1) + "%").join(", "))),
        ("OKLCH", format!("oklch({} {} {})", short(v.l, 5), if gray { "0".into() } else { short(v.c, 5) }, if gray { "0".into() } else { turn(v.h, 3) })),
    ];
    out.extend(names().iter().filter(|n| n.css && n.hex == c).map(|n| ("CSS name", n.css_name())));
    out
}
/// Reads HEX with 3 or 6 digits, `rgb()`, `hsl()`, `cmyk()` and `device-cmyk()`.
pub fn parse(s: &str) -> Option<Hex> {
    let s = s.trim().to_lowercase();
    let d = s.strip_prefix('#').unwrap_or(&s);
    if d.bytes().all(|b| b.is_ascii_hexdigit()) && matches!(d.len(), 3 | 6) {
        let d = if d.len() == 3 { d.chars().flat_map(|c| [c, c]).collect() } else { d.to_string() };
        return u32::from_str_radix(&d, 16).ok().map(Hex::of);
    }
    let (kind, rest) = s.split_once('(')?;
    let rest = rest.strip_suffix(')')?.trim();
    let part: Vec<&str> = if rest.contains(',') { rest.split(',').map(str::trim).collect() } else { rest.split_whitespace().collect() };
    let num = |s: &str| if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'+' | b'-')) { None } else { s.parse::<f64>().ok() };
    let within = |v: f64, most: f64| (0.0..=most).contains(&v).then_some(v);
    match (kind, part.as_slice()) {
        ("rgb", [r, g, b]) => {
            let c = [within(num(r)?, 255.0)?, within(num(g)?, 255.0)?, within(num(b)?, 255.0)?];
            Some(from_rgb(c.map(|v| v / 255.0)))
        }
        ("hsl", [h, s, l]) => {
            let h = num(h.strip_suffix("deg").unwrap_or(h))?.rem_euclid(360.0);
            let (s, l) = (within(num(s.strip_suffix('%')?)?, 100.0)? / 100.0, within(num(l.strip_suffix('%')?)?, 100.0)? / 100.0);
            let hi = l + s * if l < 0.5 { l } else { 1.0 - l };
            let lo = 2.0 * l - hi;
            let mid = hi - (hi - l) * 2.0 * ((h / 60.0) % 2.0 - 1.0).abs();
            Some(from_rgb(match (h / 60.0) as u8 { 0 => [hi, mid, lo], 1 => [mid, hi, lo], 2 => [lo, hi, mid], 3 => [lo, mid, hi], 4 => [mid, lo, hi], _ => [hi, lo, mid] }))
        }
        ("cmyk" | "device-cmyk", [_, _, _, _]) => {
            // in CSS, a number without a percent sign goes from 0 to 1
            let full = if kind == "cmyk" { 1.0 } else { 100.0 };
            let mut v = [0.0; 4];
            for (v, s) in v.iter_mut().zip(&part) {
                *v = within(match s.strip_suffix('%') { Some(s) => num(s)?, None => num(s)? * full }, 100.0)?;
            }
            Some(from_cmyk(v))
        }
        _ => None,
    }
}

/* ───────── ramps and harmonies ───────── */

pub const STEPS: usize = 8;
fn ramp(c: Hex, at: impl Fn(Lch, f64) -> Lch) -> Vec<Hex> {
    let base = to_lch(c);
    (0..STEPS).map(|i| if i == 0 { c } else { from_lch(at(base, i as f64 / (STEPS - 1) as f64)) }).collect()
}
/// Toward white.
pub fn tints(c: Hex) -> Vec<Hex> {
    ramp(c, |v, t| Lch { l: v.l + (1.0 - v.l) * t * 0.875, c: v.c * (1.0 - t * 0.875), h: v.h })
}
/// Toward black, as far as the hue can still be seen.
pub fn shades(c: Hex) -> Vec<Hex> {
    ramp(c, |v, t| {
        let floor = (v.l * 0.4).min(0.25);
        let k = if v.l == 0.0 { 0.0 } else { 1.0 - (1.0 - floor / v.l) * t };
        Lch { l: v.l * k, c: v.c * k, h: v.h }
    })
}
/// Toward a gray that is as light.
pub fn tones(c: Hex) -> Vec<Hex> {
    ramp(c, |v, t| Lch { c: v.c * (1.0 - t * 0.875), ..v })
}
/// The steps that users of Tailwind know: number, usual lightness and strength.
const SCALE: [(u32, f64, f64); 11] = [
    (50, 0.977, 0.08), (100, 0.95, 0.2), (200, 0.905, 0.38), (300, 0.84, 0.63), (400, 0.754, 0.86), (500, 0.683, 0.95),
    (600, 0.598, 0.93), (700, 0.515, 0.81), (800, 0.446, 0.67), (900, 0.395, 0.54), (950, 0.278, 0.38),
];
/// From 50 to 950. The color itself stays exact, at the step that is nearest to its lightness.
pub fn scale(c: Hex) -> Vec<(u32, Hex)> {
    let v = to_lch(c);
    let off = |i: usize| (SCALE[i].1 - v.l).abs();
    let main = (0..SCALE.len()).fold(0, |best, i| if off(i) < off(best) { i } else { best });
    let anchor = SCALE[main];
    SCALE.iter().enumerate().map(|(i, &(step, usual, strength))| {
        if i == main {
            return (step, c);
        }
        let end = SCALE[if i < main { 0 } else { SCALE.len() - 1 }].1;
        (step, from_lch(Lch { l: end + (usual - end) / (anchor.1 - end) * (v.l - end), c: v.c * (strength / anchor.2).min(1.0), h: v.h }))
    }).collect()
}

pub struct Harmony {
    pub name: &'static str,
    pub about: &'static str,
    /// degrees from the main color, which is 0
    pub turns: &'static [f64],
}
pub const HARMONIES: [Harmony; 6] = [
    Harmony { name: "Complementary", about: "Opposite on the wheel. Good for making one thing stand out.", turns: &[0.0, 180.0] },
    Harmony { name: "Split complementary", about: "The two beside the opposite. Stands out too, but softer.", turns: &[0.0, 150.0, 210.0] },
    Harmony { name: "Analogous", about: "Neighbors on the wheel. Good for a calm, natural look.", turns: &[-30.0, 0.0, 30.0] },
    Harmony { name: "Triadic", about: "Three, evenly spread. Good for a lively, balanced look.", turns: &[0.0, 120.0, 240.0] },
    Harmony { name: "Square", about: "Four, evenly spread. Good when you need many colors.", turns: &[0.0, 90.0, 180.0, 270.0] },
    Harmony { name: "Tetradic", about: "Two pairs of opposites, in a rectangle. Use one color the most.", turns: &[0.0, 60.0, 180.0, 240.0] },
];
/// None for colors without a hue to turn, and for a few that are almost black.
pub fn related(c: Hex) -> Option<Vec<Vec<Hex>>> {
    if is_neutral(c) {
        return None;
    }
    let own = to_hsb(c);
    HARMONIES.iter().map(|h| {
        let v: Vec<Hex> = h.turns.iter().map(|t| from_hsb(Hsb { h: own.h + t, ..own })).collect();
        (1..v.len()).all(|i| !v[..i].contains(&v[i])).then_some(v)
    }).collect()
}
/// One hue in five steps from light to dark; the color keeps its place among them.
pub fn monochromatic(c: Hex) -> Vec<Hex> {
    let v = to_lch(c);
    let (light, dark) = (if v.l > 0.8 { v.l } else { 0.93 }, if v.l < 0.4 { v.l } else { 0.27 });
    let main = round(4.0 * (light - v.l) / (light - dark));
    (0..5).map(|i| {
        let i = i as f64;
        if i == main {
            return c;
        }
        from_lch(Lch { l: if i < main { light + (v.l - light) * i / main } else { dark + (v.l - dark) * (4.0 - i) / (4.0 - main) }, ..v })
    }).collect()
}
/// The edge of the small wheels: pale, and equally light all the way.
pub fn pale_wheel() -> &'static [Hex; 24] {
    static W: OnceLock<[Hex; 24]> = OnceLock::new();
    W.get_or_init(|| std::array::from_fn(|i| from_lch(Lch { l: 0.82, c: 0.1, h: to_lch(from_hsb(Hsb { h: i as f64 * 15.0, s: 100.0, b: 100.0 })).h })))
}
pub fn inverse(c: Hex) -> Hex {
    Hex(c.0.map(|v| 255 - v))
}

/* ───────── contrast ───────── */

fn luminance(c: Hex) -> f64 {
    let [r, g, b] = c.part().map(linear);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}
pub fn contrast(a: Hex, b: Hex) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
/// Cut after two decimals, so that what fails never looks like a pass.
pub fn ratio_words(r: f64) -> String {
    format!("{:.2}", (r * 100.0 + 1e-9).floor() / 100.0)
}
/// Black or white, whichever is easier to read on it.
pub fn label_on(c: Hex) -> Hex {
    if contrast(Hex::BLACK, c) >= contrast(Hex::WHITE, c) { Hex::BLACK } else { Hex::WHITE }
}
/// The lightness a color has to go down to, and the one it has to go up to, so that it can be read beside `other`.
pub fn limits(v: Lch, other: Hex, target: f64) -> (Option<f64>, Option<f64>) {
    let (lum, start) = (luminance(other), to_lch(other).l);
    let find = |end: f64| {
        let ok = |l: f64| {
            let c = from_lch(Lch { l, ..v });
            let x = luminance(c);
            (if end == 0.0 { x < lum } else { x > lum }) && contrast(c, other) >= target
        };
        if !ok(end) {
            return None;
        }
        let (mut fail, mut pass) = (start, end);
        while (pass - fail).abs() > 0.0005 {
            let mid = (pass + fail) / 2.0;
            if ok(mid) { pass = mid } else { fail = mid }
        }
        Some(pass)
    };
    (find(0.0), find(1.0))
}
/// Makes a pair reach the target with the least change of lightness: in `side` (0 or 1) where that is enough, else in the
/// other one, else in both. There is always an answer, because black on white reaches 21.
pub fn adjust(pair: [Lch; 2], side: usize, target: f64) -> [Lch; 2] {
    for (i, kept) in [(side, 1 - side), (1 - side, side)] {
        let l = pair[i].l;
        let to = match limits(pair[i], from_lch(pair[kept]), target) {
            (Some(d), Some(u)) => Some(if l - d <= u - l { d } else { u }),
            (d, u) => d.or(u),
        };
        if let Some(l) = to {
            let mut out = pair;
            out[i].l = l;
            return out;
        }
    }
    let ends = if pair[0].l <= pair[1].l { [0.0, 1.0] } else { [1.0, 0.0] };
    let at = |t: f64| [0, 1].map(|i| Lch { l: pair[i].l + (ends[i] - pair[i].l) * t, ..pair[i] });
    let (mut fail, mut pass) = (0.0, 1.0);
    while pass - fail > 0.0005 {
        let mid = (pass + fail) / 2.0;
        let [a, b] = at(mid).map(from_lch);
        if contrast(a, b) >= target { pass = mid } else { fail = mid }
    }
    at(pass)
}

/* ───────── names ───────── */

pub const FAMILIES: [(&str, Hex); 10] = [
    ("Red", Hex::of(0xE5342C)), ("Orange", Hex::of(0xFF9230)), ("Yellow", Hex::of(0xFFD02E)), ("Green", Hex::of(0x35B558)), ("Teal", Hex::of(0x19AFB5)),
    ("Blue", Hex::of(0x2A7DE1)), ("Purple", Hex::of(0x8F4FD6)), ("Pink", Hex::of(0xFF7FA8)), ("Brown", Hex::of(0x93663F)), ("Neutral", Hex::of(0x8E8E93)),
];
pub const TONES: [&str; 5] = ["Light", "Soft", "Medium", "Vivid", "Dark"];

pub struct Name {
    pub name: &'static str,
    pub hex: Hex,
    /// which of the `FAMILIES`
    pub family: usize,
    /// CSS knows it too
    pub css: bool,
    lab: [f64; 3],
    words: String,
}
impl Name {
    pub fn css_name(&self) -> String {
        self.name.replace(' ', "").to_lowercase()
    }
}
/// Small letters without accents, "gray" in one spelling, and one space between words.
fn plain(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars().flat_map(char::to_lowercase) {
        let c = match c {
            '\'' | '’' | '\u{300}'..='\u{36f}' => continue,
            'à'..='å' | 'ā' => 'a',
            'ç' => 'c',
            'è'..='ë' | 'ē' => 'e',
            'ì'..='ï' | 'ī' => 'i',
            'ñ' => 'n',
            'ò'..='ö' | 'ō' => 'o',
            'ù'..='ü' | 'ū' => 'u',
            'ý' | 'ÿ' => 'y',
            'a'..='z' => c,
            _ => ' ',
        };
        if c != ' ' || !(out.is_empty() || out.ends_with(' ')) {
            out.push(c);
        }
    }
    out.trim_end().replace("grey", "gray")
}
/// Sorts a color by eye.
fn family([l, a, b]: [f64; 3]) -> usize {
    let (c, h) = (a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.0));
    let neutral = if l > 0.9 { if (40.0..115.0).contains(&h) { 0.038 } else { 0.022 } } else if l > 0.8 { 0.03 } else if l < 0.25 { 0.05 } else { 0.045 };
    if c < neutral {
        return 9;
    }
    if !(2.0..330.0).contains(&h) {
        return if l > 0.55 { 7 } else { 6 };
    }
    if h < 36.0 {
        if h >= 10.0 && l < 0.7 && c < 0.09 {
            return 8;
        }
        if l > 0.7 {
            return if h >= 24.0 && c > 0.16 { 1 } else { 7 };
        }
        return if l > 0.6 && h < 8.0 { 7 } else { 0 };
    }
    // brown is orange or yellow that is dark or dull
    let brown = if l < 0.55 { 0.15 } else if l < 0.66 { 0.135 } else if h >= 50.0 && l < 0.86 { 0.11 } else { 0.0 };
    if h < 103.0 && c < brown {
        return 8;
    }
    match h {
        h if h < 80.0 => 1,
        h if h < (if l > 0.9 { 123.0 } else if l > 0.62 { 117.0 } else { 103.0 }) => 2,
        h if h < 160.0 => 3,
        h if h < 204.0 => 4,
        h if h < (if l > 0.85 { 283.0 } else { 287.0 }) => 5,
        _ => 6,
    }
}
/// All of them, from light to dark.
pub fn names() -> &'static [Name] {
    static N: OnceLock<Vec<Name>> = OnceLock::new();
    N.get_or_init(|| {
        include_str!("color-names.txt").lines().filter_map(|l| {
            let (hex, name) = (Hex::of(u32::from_str_radix(l.get(..6)?, 16).ok()?), l.get(7..)?);
            let (lab, low) = (lab(hex), name.to_lowercase());
            // pink and brown are shades of other hues, so the word says more than any limit
            let family = if low.ends_with("pink") { 7 } else if low.ends_with("brown") { 8 } else { family(lab) };
            Some(Name { name, hex, family, css: l.as_bytes()[6] == b'*', lab, words: plain(name) })
        }).collect()
    })
}
fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}
/// The names that look most like a color, nearest first, and how far they are: 0.02 is the least that most people notice.
pub fn nearest(c: Hex, count: usize) -> Vec<(&'static Name, f64)> {
    let at = lab(c);
    let mut v: Vec<_> = names().iter().map(|n| (n, apart(n.lab, at))).collect();
    v.sort_by(|a, b| a.1.total_cmp(&b.1));
    v.truncate(count);
    v
}
/// The nearest name, and words that say how near it is; no words when it is the color itself.
pub fn called(c: Hex) -> (&'static Name, &'static str) {
    let at = lab(c);
    let (n, d) = names().iter().map(|n| (n, apart(n.lab, at))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    (n, if n.hex == c { "" } else if d < 0.02 { "Almost exactly" } else if d < 0.045 { "Close to" } else { "Nearest name:" })
}
/// A code or a name.
pub fn read(s: &str) -> Option<Hex> {
    let want = plain(s).replace(' ', "");
    parse(s).or_else(|| if want.is_empty() { None } else { names().iter().find(|n| n.words.replace(' ', "") == want).map(|n| n.hex) })
}
/// What a search finds, best first. For a code these are the names nearest to it, and the code comes along.
pub fn search(s: &str) -> (Vec<&'static Name>, Option<Hex>) {
    let (q, code) = (plain(s), parse(s));
    let near = |c: Hex| (nearest(c, 24).into_iter().map(|n| n.0).collect(), Some(c));
    // "cad" is a code and also the beginning of a name; what is surely a code has a digit, a # or brackets
    if let Some(c) = code && s.contains(|c: char| c.is_ascii_digit() || c == '#' || c == '(') {
        return near(c);
    }
    if q.is_empty() {
        return (if s.trim().is_empty() { names().iter().collect() } else { vec![] }, None);
    }
    let mut v: Vec<&Name> = names().iter().filter(|n| q.split(' ').all(|w| n.words.contains(w))).collect();
    v.sort_by_key(|n| if n.words == q { 0 } else if n.words.starts_with(&q) { 1 } else if n.words.contains(&format!(" {q}")) { 2 } else { 3 });
    match code {
        Some(c) if v.is_empty() => near(c),
        _ => (v, None),
    }
}
/// Which of the `TONES`.
pub fn tone(n: &Name) -> usize {
    let l = n.lab[0];
    if n.family == 9 {
        return if l > 0.85 { 0 } else if l > 0.45 { 2 } else { 4 };
    }
    let p = n.hex.part();
    let (hi, lo) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
    let strong = if hi == 0.0 { 0.0 } else { (hi - lo) / hi };
    if l < 0.45 { 4 } else if l > 0.8 && strong < 0.45 { 0 } else if strong < 0.7 { 1 } else { 3 }
}
/// From the lightest to the darkest, and each where it stands out the least, so that neighbors look alike.
fn evened(mut v: Vec<&'static Name>) -> Vec<&'static Name> {
    v.sort_by(|a, b| b.lab[0].total_cmp(&a.lab[0]));
    if v.len() < 3 {
        return v;
    }
    let mut row = vec![v[0], v[v.len() - 1]];
    for n in &v[1..v.len() - 1] {
        let (mut best, mut least) = (1, f64::INFINITY);
        for i in 1..row.len() {
            let extra = apart(row[i - 1].lab, n.lab) + apart(n.lab, row[i].lab) - apart(row[i - 1].lab, row[i].lab);
            if extra < least {
                (best, least) = (i, extra);
            }
        }
        row.insert(best, n);
    }
    row
}
/// Every family by its tones, without the empty ones.
pub fn walls() -> &'static [Vec<(usize, Vec<&'static Name>)>] {
    static W: OnceLock<Vec<Vec<(usize, Vec<&'static Name>)>>> = OnceLock::new();
    W.get_or_init(|| {
        (0..FAMILIES.len()).map(|f| {
            (0..TONES.len()).map(|t| (t, evened(names().iter().filter(|n| n.family == f && tone(n) == t).collect()))).filter(|g| !g.1.is_empty()).collect()
        }).collect()
    })
}

/* ───────── code for designers ───────── */

pub struct Group {
    pub label: &'static str,
    pub tokens: Vec<(String, Option<String>, Hex)>,
}
impl Group {
    fn one(label: &'static str, name: &str, c: Hex) -> Group {
        Group { label, tokens: vec![(name.into(), None, c)] }
    }
    fn many(label: &'static str, name: &str, v: impl Iterator<Item = (u32, Hex)>) -> Group {
        Group { label, tokens: v.map(|(n, c)| (name.into(), Some(n.to_string()), c)).collect() }
    }
}
pub fn color_groups(c: Hex) -> Vec<Group> {
    let ramp = |label, name, v: Vec<Hex>| Group::many(label, name, (1..).zip(v.into_iter().skip(1)));
    vec![Group::one("Main color", "main", c), Group::many("Scale 50–950", "brand", scale(c).into_iter()), ramp("Tints", "tint", tints(c)), ramp("Shades", "shade", shades(c)), ramp("Tones", "tone", tones(c))]
}
pub fn image_groups(c: Hex, palette: &[Hex]) -> Vec<Group> {
    let mut v = vec![Group::one("Picked color", "main", c)];
    if !palette.is_empty() {
        v.push(Group::many("Palette", "palette", (1..).zip(palette.iter().copied())));
    }
    v
}
pub fn pair_groups(text: Hex, back: Hex) -> Vec<Group> {
    vec![Group::one("Text", "foreground", text), Group::one("Background", "background", back)]
}
/// `kind`: 0 CSS, 1 Tailwind, 2 JSON.
pub fn write(groups: &[&Group], kind: usize) -> String {
    let all: Vec<_> = groups.iter().flat_map(|g| &g.tokens).collect();
    if kind != 2 {
        let lines = all.iter().map(|(n, s, c)| format!("  --color-{n}{}: {c};", s.as_ref().map_or(String::new(), |s| format!("-{s}"))));
        return [if kind == 0 { ":root {" } else { "@theme {" }.to_string()].into_iter().chain(lines).chain(["}".into()]).collect::<Vec<_>>().join("\n");
    }
    let parts = groups.iter().filter(|g| !g.tokens.is_empty()).map(|g| match &g.tokens[0] {
        (n, None, c) => format!("    \"{n}\": \"{c}\""),
        (n, ..) => format!("    \"{n}\": {{\n{}\n    }}", g.tokens.iter().map(|(_, s, c)| format!("      \"{}\": \"{c}\"", s.as_deref().unwrap_or(""))).collect::<Vec<_>>().join(",\n")),
    });
    format!("{{\n  \"color\": {{\n{}\n  }}\n}}", parts.collect::<Vec<_>>().join(",\n"))
}

/* ───────── the colors of a picture ───────── */

/// A picture as its bytes: red, green, blue and opacity.
#[derive(Clone, Copy)]
pub struct Pixels<'a> {
    pub w: usize,
    pub h: usize,
    pub px: &'a [u8],
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot {
    pub hex: Hex,
    pub x: f64,
    pub y: f64,
}
/// Less opaque than this counts as empty, so that a logo keeps its own colors.
const OPAQUE: u8 = 128;

impl Pixels<'_> {
    fn rgb(&self, i: usize) -> u32 {
        (self.px[i] as u32) << 16 | (self.px[i + 1] as u32) << 8 | self.px[i + 2] as u32
    }
    /// Colors are read in small squares: one pixel of a photo is mostly noise, and nobody can aim at it.
    pub fn cell(&self) -> usize {
        ((self.w.max(self.h) as f64 / 600.0 + 0.5) as usize).min(self.w).min(self.h).max(1)
    }
    /// What fills at least half of a square, or else the average. None where it is empty.
    fn square(&self, left: i64, top: i64, size: i64) -> Option<Hex> {
        let (x0, x1) = (left.max(0), (left + size).min(self.w as i64));
        let (y0, y1) = (top.max(0), (top + size).min(self.h as i64));
        let all = || (y0..y1).flat_map(|y| (x0..x1).map(move |x| (y as usize * self.w + x as usize) * 4)).filter(|&i| self.px[i + 3] >= OPAQUE);
        let (mut sum, mut n, mut common, mut lead) = ([0u64; 3], 0u64, 0, 0i64);
        for i in all() {
            let c = self.rgb(i);
            if lead == 0 {
                common = c;
            }
            lead += if c == common { 1 } else { -1 };
            (0..3).for_each(|k| sum[k] += self.px[i + k] as u64);
            n += 1;
        }
        if n == 0 {
            return None;
        }
        let same = all().filter(|&i| self.rgb(i) == common).count() as u64;
        Some(if same * 2 >= n { Hex::of(common) } else { Hex(sum.map(|s| round(s as f64 / n as f64) as u8)) })
    }
    /// The squares around a place, `count` (odd) in each direction.
    pub fn around(&self, x: f64, y: f64, count: usize) -> Vec<Option<Hex>> {
        let size = self.cell() as i64;
        let start = |at: f64, len: usize| (round(at - size as f64 / 2.0) as i64).min(len as i64 - size).max(0) - size * (count as i64 - 1) / 2;
        let (left, top) = (start(x, self.w), start(y, self.h));
        (0..(count * count) as i64).map(|i| self.square(left + i % count as i64 * size, top + i / count as i64 * size, size)).collect()
    }
    pub fn at(&self, x: f64, y: f64) -> Option<Hex> {
        self.around(x, y, 1)[0]
    }

    /// True for a pixel that only mixes the two beside it, as along the smooth edge of a letter.
    fn blends(&self, at: usize, one: usize, other: usize) -> bool {
        if self.px[one + 3] < OPAQUE || self.px[other + 3] < OPAQUE {
            return false;
        }
        let (mut across, mut a, mut b) = (0, 0, 0);
        for k in 0..3 {
            let [v, p, q] = [at, one, other].map(|i| self.px[i + k] as i32);
            if v < p.min(q) - 8 || v > p.max(q) + 8 {
                return false;
            }
            across += (p - q).abs();
            a += (v - p).abs();
            b += (v - q).abs();
        }
        across > 60 && a > 20 && b > 20
    }
    /// Pixels spread evenly over the picture, without empty ones and blends.
    fn samples(&self) -> Vec<Sample> {
        let (w, h) = (self.w, self.h);
        let step = (w.max(h) as f64 / 160.0).max(1.0);
        let (cols, rows) = ((w as f64 / step).ceil() as usize, (h as f64 / step).ceil() as usize);
        // each is shifted a little, or a thin bar could hide between them
        let place = |i: usize, n: usize, len: usize, shift: f64| ((i as f64 + shift % 1.0) * len as f64 / n as f64) as usize;
        let (mut out, mut blends) = (vec![], vec![]);
        for r in 0..rows {
            for c in 0..cols {
                let x = place(c, cols, w, c as f64 * 0.618 + r as f64 * 0.755);
                let y = place(r, rows, h, r as f64 * 0.618 + c as f64 * 0.755);
                let at = (y * w + x) * 4;
                if self.px[at + 3] < OPAQUE {
                    continue;
                }
                let blend = x > 0 && x < w - 1 && self.blends(at, at - 4, at + 4) || y > 0 && y < h - 1 && self.blends(at, at - w * 4, at + w * 4);
                if blend { &mut blends } else { &mut out }.push(Sample { x, y, rgb: self.rgb(at) });
            }
        }
        if out.is_empty() { blends } else { out }
    }
    /// The main colors, largest area first, each with a place that shows it. Small but striking ones are among them.
    pub fn palette(&self, count: usize) -> Vec<Spot> {
        let samples = self.samples();
        if samples.is_empty() {
            return vec![];
        }
        let total = samples.len();
        let groups: Vec<(Cloud, Spot)> = sorted(rough(samples)).into_iter().map(|mut g| {
            let s = self.best(&g);
            g.look = look_of(s.hex.num());
            (g, s)
        }).collect();
        choose(groups, total, count)
    }
    fn best(&self, g: &Cloud) -> Spot {
        let (mut at, mut counts) = (HashMap::new(), Vec::<(u32, usize)>::new());
        for s in &g.all {
            let i = *at.entry(s.rgb).or_insert_with(|| { counts.push((s.rgb, 0)); counts.len() - 1 });
            counts[i].1 += 1;
        }
        let (common, times) = counts.iter().fold(counts[0], |b, e| if e.1 > b.1 { *e } else { b });
        // a drawing is full of one exact color; in a photo nearly every pixel differs, so the middle one is better
        let flat = times as f64 > g.all.len() as f64 * 0.2;
        let target = if flat { look_of(common) } else { g.look };
        let mut list: Vec<Sample> = if flat {
            g.all.iter().filter(|s| s.rgb == common).copied().collect()
        } else {
            let mut v: Vec<(f64, Sample)> = g.all.iter().map(|s| (apart(look_of(s.rgb), target), *s)).collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            v.into_iter().take(48).map(|v| v.1).collect()
        };
        let n = list.len() as f64;
        let (mx, my) = (list.iter().map(|s| s.x as f64).sum::<f64>() / n, list.iter().map(|s| s.y as f64).sum::<f64>() / n);
        let off = |s: &Sample| (s.x as f64 - mx).hypot(s.y as f64 - my) / (self.w as f64).hypot(self.h as f64);
        list.sort_by(|a, b| off(a).total_cmp(&off(b)));
        let mut best = (f64::INFINITY, Spot { hex: Hex::of(common), x: 0.0, y: 0.0 });
        for s in list.iter().take(48) {
            let (x, y) = (s.x as f64 + 0.5, s.y as f64 + 0.5);
            let Some(hex) = self.at(x, y) else { continue };
            let score = apart(look_of(hex.num()), target) + off(s) * 0.01;
            if score < best.0 {
                best = (score, Spot { hex, x, y });
            }
        }
        best.1
    }
}
#[derive(Clone, Copy)]
struct Sample {
    x: usize,
    y: usize,
    rgb: u32,
}
struct Cloud {
    look: [f64; 3],
    all: Vec<Sample>,
}
/// OKLab, changed to tell the colors of a picture apart: hue counts for more than shading, and dark colors sit closer.
fn look(rgb: [f64; 3]) -> [f64; 3] {
    let [l, a, b] = lab_of(rgb.map(|v| v / 255.0));
    let k = l.powf(0.7);
    [l * k, 2.0 * a * k, 2.0 * b * k]
}
fn look_of(c: u32) -> [f64; 3] {
    look(Hex::of(c).0.map(|v| v as f64))
}
/// Nearly equal pixels first, so that the slow part has far fewer to compare.
fn rough(samples: Vec<Sample>) -> Vec<Cloud> {
    let (mut at, mut boxes) = (HashMap::new(), Vec::<Vec<Sample>>::new());
    for s in samples {
        let i = *at.entry(s.rgb & 0xf8f8f8).or_insert_with(|| { boxes.push(vec![]); boxes.len() - 1 });
        boxes[i].push(s);
    }
    boxes.into_iter().map(|all| {
        let mean = [16, 8, 0].map(|k| all.iter().map(|s| (s.rgb >> k & 255) as f64).sum::<f64>() / all.len() as f64);
        Cloud { look: look(mean), all }
    }).collect()
}
/// Weighted k-means, from colors that are far apart, so the same picture always gives the same result.
fn sorted(rough: Vec<Cloud>) -> Vec<Cloud> {
    let mut near = vec![f64::INFINITY; rough.len()];
    let mut centers: Vec<[f64; 3]> = vec![];
    let mut next = Some((0..rough.len()).fold(0, |b, i| if rough[i].all.len() > rough[b].all.len() { i } else { b }));
    while let Some(c) = next.filter(|_| centers.len() < 16) {
        let c = rough[c].look;
        centers.push(c);
        next = None;
        let mut best = 0.0;
        for (i, g) in rough.iter().enumerate() {
            near[i] = near[i].min(apart(g.look, c));
            let score = near[i].powi(2) * (g.all.len() as f64).sqrt();
            if score > best {
                (best, next) = (score, Some(i));
            }
        }
    }
    let mut homes: Vec<Vec<usize>> = vec![];
    for _ in 0..10 {
        let mut slot = vec![usize::MAX; centers.len()];
        homes = vec![];
        for (i, g) in rough.iter().enumerate() {
            let (mut home, mut least) = (0, f64::INFINITY);
            for (k, c) in centers.iter().enumerate() {
                let d = apart(g.look, *c);
                if d < least {
                    (home, least) = (k, d);
                }
            }
            if slot[home] == usize::MAX {
                slot[home] = homes.len();
                homes.push(vec![]);
            }
            homes[slot[home]].push(i);
        }
        centers = homes.iter().map(|m| {
            let n: usize = m.iter().map(|&i| rough[i].all.len()).sum();
            std::array::from_fn(|k| m.iter().map(|&i| rough[i].look[k] * rough[i].all.len() as f64).sum::<f64>() / n as f64)
        }).collect();
    }
    homes.iter().zip(centers).map(|(m, look)| Cloud { look, all: m.iter().flat_map(|&i| rough[i].all.iter().copied()).collect() }).collect()
}
/// The largest first, then those that are both large and unlike the ones before.
fn choose(groups: Vec<(Cloud, Spot)>, total: usize, count: usize) -> Vec<Spot> {
    let share = |i: usize| groups[i].0.all.len() as f64 / total as f64;
    let mut rest: Vec<usize> = (0..groups.len()).filter(|&i| share(i) >= 0.004).collect();
    rest.sort_by(|&a, &b| share(b).total_cmp(&share(a)));
    let mut chosen: Vec<usize> = vec![];
    let mut next = rest.first().copied();
    while let Some(i) = next {
        chosen.push(i);
        rest.retain(|&r| r != i);
        next = None;
        if chosen.len() == count {
            break;
        }
        let mut best = 0.0;
        for &r in &rest {
            let d = chosen.iter().map(|&c| apart(groups[r].0.look, groups[c].0.look)).fold(f64::INFINITY, f64::min);
            let score = if d < 0.09 { 0.0 } else { share(r).powf(0.4) * d.min(0.4).powf(1.5) };
            if score > best {
                (best, next) = (score, Some(r));
            }
        }
    }
    if chosen.is_empty() {
        return vec![];
    }
    // those that were left out count toward the chosen one that they look most like
    let mut area = vec![0; chosen.len()];
    for (g, _) in &groups {
        let d = |k: usize| apart(groups[chosen[k]].0.look, g.look);
        area[(0..chosen.len()).fold(0, |b, k| if d(k) < d(b) { k } else { b })] += g.all.len();
    }
    let mut order: Vec<usize> = (0..chosen.len()).collect();
    order.sort_by(|&a, &b| area[b].cmp(&area[a]));
    order.into_iter().map(|k| groups[chosen[k]].1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn hexes(v: &Value) -> Vec<Hex> {
        v.as_array().unwrap().iter().map(|v| parse(v.as_str().unwrap()).unwrap()).collect()
    }
    fn places(v: &[Spot]) -> Vec<String> {
        v.iter().map(|s| format!("{} {} {}", s.hex, s.x, s.y)).collect()
    }

    /// Every answer that the original gave.
    #[test]
    fn it_agrees_with_colorstudio() {
        let t: Value = serde_json::from_str(include_str!("../tests/color.json")).unwrap();
        for e in t["colors"].as_array().unwrap() {
            let c = parse(e["hex"].as_str().unwrap()).unwrap();
            assert_eq!(codes(c).iter().take(5).map(|c| c.1.clone()).collect::<Vec<_>>(), serde_json::from_value::<Vec<String>>(e["codes"].clone()).unwrap());
            for (f, k) in [(tints as fn(Hex) -> Vec<Hex>, "tints"), (shades, "shades"), (tones, "tones"), (monochromatic, "mono")] {
                assert_eq!(f(c), hexes(&e[k]), "{k} of {c}");
            }
            assert_eq!(scale(c).into_iter().map(|s| s.1).collect::<Vec<_>>(), hexes(&e["scale"]), "{c}");
            assert_eq!(related(c), e["related"].as_array().map(|v| v.iter().map(hexes).collect::<Vec<_>>()), "{c}");
            assert_eq!(nearest(c, 3).iter().map(|n| n.0.name).collect::<Vec<_>>(), serde_json::from_value::<Vec<String>>(e["near"].clone()).unwrap());
            assert_eq!([-100.0, -35.0, 60.0].map(|w| warmed(to_hsb(c), w)).to_vec(), hexes(&e["warm"]), "{c}");
            for (i, goal) in [3.0, 4.5, 7.0].into_iter().enumerate() {
                let back = parse(e["back"].as_str().unwrap()).unwrap();
                for side in 0..2 {
                    assert_eq!(adjust([to_lch(c), to_lch(back)], side, goal).map(from_lch).to_vec(), hexes(&e["fixed"][i][side]), "{c} on {back}, {goal}");
                }
            }
            assert_eq!(ratio_words(contrast(c, parse(e["back"].as_str().unwrap()).unwrap())), e["ratio"].as_str().unwrap());
            for c2 in codes(c).iter().take(5).filter(|c| c.0 != "OKLCH" && c.0 != "CMYK" && c.0 != "HSL") {
                assert_eq!(parse(&c2.1), Some(c));
            }
        }
        for (s, v) in t["parse"].as_object().unwrap() {
            assert_eq!(read(s), v.as_str().and_then(parse), "{s}");
        }
        for (s, v) in t["search"].as_object().unwrap() {
            assert_eq!(search(s).0.iter().take(12).map(|n| n.name).collect::<Vec<_>>(), serde_json::from_value::<Vec<String>>(v.clone()).unwrap(), "{s}");
        }
        let all: Vec<String> = names().iter().map(|n| format!("{}{}", n.family, tone(n))).collect();
        assert_eq!(all.concat(), t["families"].as_str().unwrap());
        let first: Vec<String> = walls().iter().flat_map(|f| f.iter().map(|g| g.1.iter().take(6).map(|n| n.name).collect::<Vec<_>>().join("|"))).collect();
        assert_eq!(first, serde_json::from_value::<Vec<String>>(t["walls"].clone()).unwrap());
        for (k, v) in t["export"].as_array().unwrap().iter().enumerate() {
            assert_eq!(write(&color_groups(Hex::of(0x70E6D2)).iter().collect::<Vec<_>>(), k), v.as_str().unwrap());
        }
    }

    /// The same made-up pictures as in the script that asked the original.
    #[test]
    fn it_sees_the_same_in_pictures() {
        let t: Value = serde_json::from_str(include_str!("../tests/color.json")).unwrap();
        for (k, want) in t["pictures"].as_array().unwrap().iter().enumerate() {
            let (w, h) = [(64usize, 48usize), (900, 700), (1300, 500)][k];
            let mut px = vec![];
            for y in 0..h {
                for x in 0..w {
                    px.extend(match k {
                        0 => if x < 8 { [0, 0, 0, 0] } else if x < 40 { [230, 52, 44, 255] } else if y < 20 { [255, 255, 255, 255] } else { [42, 125, 225, 255] },
                        1 => [(x * 255 / w) as u8, (y * 255 / h) as u8, ((x * 7 + y * 13) % 256) as u8, 255],
                        _ => if (x / 90 + y / 90) % 5 == 0 { [250, 200, (x % 9) as u8, 255] } else { [20 + (y * 60 / h) as u8, 90 + ((x * 31 + y * 17) % 23) as u8, 120, 255] },
                    });
                }
            }
            let p = Pixels { w, h, px: &px };
            assert_eq!(places(&p.palette(6)), serde_json::from_value::<Vec<String>>(want.clone()).unwrap(), "picture {k}");
        }
        let empty = Pixels { w: 3, h: 3, px: &[0; 36] };
        assert!(empty.palette(6).is_empty() && empty.at(1.0, 1.0).is_none());
    }

    #[test]
    fn a_marker_stays_while_its_color_goes_dark() {
        let start = to_hsb(Hex::of(0x3366CC));
        let mut at = start;
        for b in [80.0, 12.0, 1.0, 0.0, 5.0, 100.0] {
            at = to_hsb_near(from_hsb(Hsb { b, ..start }), at);
            assert_eq!((at.h, at.s), (start.h, start.s));
        }
        for i in 0..20000u32 {
            let c = Hex::of(i.wrapping_mul(0x9e3779) % 0x1000000);
            assert_eq!(from_hsb(to_hsb(c)), c);
        }
    }
}
