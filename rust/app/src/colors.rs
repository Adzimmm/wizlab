//! The color tool: ColorStudio inside WizLab, without its gradients. The sums are in the engine; here is what is chosen and how it looks.

use crate::app::*;
use crate::gfx::*;
use crate::parts::*;
use crate::ui::*;
use crate::views::{HERE, heading, inside};
use serde::{Deserialize, Serialize};
use std::path::Path;
use wizlab_engine::color::{self, Hex, Hsb, Lch, Pixels, Spot};
use wizlab_engine::{DynamicImage, Res, RgbaImage, files};

/// What is remembered of it.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorSet {
    /// Color, Contrast, Image, Library or Export
    pub tab: u8,
    pub main: u32,
    /// text and its background
    pub pair: [u32; 2],
    /// the sliders are inks
    pub inks: bool,
    pub goal: u8,
    /// which of the pair is changed
    pub side: u8,
    /// which family of names; one more than there are is all of them
    pub family: u8,
    /// what is exported, as what, and the groups that are left out
    pub from: u8,
    pub kind: u8,
    pub skip: u16,
}
impl Default for ColorSet {
    fn default() -> ColorSet {
        ColorSet { tab: 0, main: 0x70E6D2, pair: [0x70E6D2, 0xFFFFFF], inks: false, goal: 1, side: 0, family: ALL, from: 0, kind: 0, skip: 0 }
    }
}
const ALL: u8 = color::FAMILIES.len() as u8;
const TABS: Names = &[(0, "Color"), (1, "Contrast"), (2, "Image"), (3, "Library"), (4, "Export")];
const GOALS: [(&str, f64, &str, &str); 3] = [
    ("Headings", 3.0, "AA", "Headings, from 24 px, and icons need"), ("Body text", 4.5, "AA", "Body text needs"),
    ("Extra clear", 7.0, "AAA", "Extra clear text, for people with low vision, needs"),
];
/// Hue, saturation, brightness, temperature, then the inks: what each is called, and from where to where it goes.
const SLIDERS: [(&str, f64, f64, usize); 8] = [
    ("Hue", 0.0, 360.0, 25), ("Saturation", 0.0, 100.0, 7), ("Brightness", 0.0, 100.0, 11), ("Temperature", -100.0, 100.0, 9),
    ("Cyan", 0.0, 100.0, 2), ("Magenta", 0.0, 100.0, 2), ("Yellow", 0.0, 100.0, 2), ("Black", 0.0, 100.0, 2),
];
/// From the edge of the wheel to where its marker stops.
const MARGIN: f32 = 14.0;
const LENS: f32 = 124.0;
/// Colors across the lens, an odd number.
const CELLS: usize = 13;

pub struct Photo {
    pub name: String,
    pub px: RgbaImage,
    pub small: DynamicImage,
    pub palette: Vec<Spot>,
}
/// Opens a picture for picking: its pixels as they are, if they are not far more than a screen has.
pub fn read_photo(p: &Path) -> Res<Photo> {
    let i = wizlab_engine::images::decode_at(p, 1200)?;
    let k = (8_388_608.0 / (i.width() as f64 * i.height() as f64)).sqrt();
    let i = if k < 1.0 { wizlab_engine::images::shrink(i.clone(), (i.width().max(i.height()) as f64 * k) as u32) } else { i };
    let small = wizlab_engine::images::shrink(i.clone(), crate::work::LARGE);
    let px = i.into_rgba8();
    let palette = pixels(&px).palette(6);
    if palette.is_empty() {
        return Err("This picture is fully transparent, so it has no colors to pick.".into());
    }
    Ok(Photo { name: files::name(p), px, small, palette })
}
fn pixels(i: &RgbaImage) -> Pixels<'_> {
    Pixels { w: i.width() as usize, h: i.height() as usize, px: i.as_raw() }
}

/// What is only known while the program runs.
pub struct Pad {
    /// The sliders keep their places here, because a code rounds: black and gray have no hue to read back.
    hsb: Hsb,
    warm: f64,
    hsb_of: Hex,
    inks: [f64; 4],
    inks_of: Hex,
    held: [Lch; 2],
    held_of: [Hex; 2],
    /// the colors before this one
    past: Vec<u32>,
    /// the pair before and after it was adjusted
    fixed: Option<[[u32; 2]; 2]>,
    pub photo: Option<(Photo, Tex)>,
    pub photo_no: u64,
    pub opening: bool,
    pub photo_bad: Option<String>,
    spot: Option<Spot>,
    /// the place under the pointer, in parts of the picture, and the color there
    aim: Option<(f32, f32, Option<Hex>)>,
    lens: Option<Tex>,
    wheels: Option<[Tex; 2]>,
    /// colors to choose from while a name is typed
    hint: Option<(u8, Rect, Vec<(&'static str, Hex)>)>,
}
impl Pad {
    pub fn hide_lens(&mut self) {
        self.aim = None;
    }
}
impl Default for Pad {
    fn default() -> Pad {
        let l = Lch { l: 0.0, c: 0.0, h: 0.0 };
        Pad {
            hsb: Hsb { h: 0.0, s: 0.0, b: 0.0 }, warm: 0.0, hsb_of: Hex::BLACK, inks: [0.0, 0.0, 0.0, 100.0], inks_of: Hex::BLACK, held: [l; 2], held_of: [Hex::BLACK; 2],
            past: vec![], fixed: None, photo: None, photo_no: 0, opening: false, photo_bad: None, spot: None, aim: None, lens: None, wheels: None, hint: None,
        }
    }
}

fn rgb(c: Hex) -> Rgb {
    c.0.map(|v| v as f32 / 255.0)
}
/// The large wheel at full brightness, and the pale ring of the small ones. Red is at the right, and hues go against the clock.
fn wheels() -> [DynamicImage; 2] {
    let pale = color::pale_wheel();
    let draw = |size: u32, f: &dyn Fn(f64, f64) -> [u8; 4]| {
        let m = size as f64 / 2.0;
        DynamicImage::ImageRgba8(RgbaImage::from_fn(size, size, |x, y| {
            let (x, y) = (x as f64 + 0.5 - m, m - y as f64 - 0.5);
            image::Rgba(f(y.atan2(x).to_degrees().rem_euclid(360.0), x.hypot(y) / m))
        }))
    };
    let edge = 1.0 - MARGIN as f64 / 104.0;
    [
        draw(440, &|h, r| { let c = color::from_hsb(Hsb { h, s: (r / edge).min(1.0) * 100.0, b: 100.0 }).0; [c[0], c[1], c[2], 255] }),
        draw(192, &|h, r| {
            let (i, t) = ((h / 15.0) as usize % 24, (h / 15.0).fract() as f32);
            let c = blend(rgb(pale[i]), rgb(pale[(i + 1) % 24]), t).map(|v| (v * 255.0).round() as u8);
            let a = ((0.97 - r) * 96.0).clamp(0.0, 1.0) * ((r - 0.79) * 96.0).clamp(0.0, 1.0);
            [c[0], c[1], c[2], (a * 255.0) as u8]
        }),
    ]
}
/// A track that shows the colors it leads to. They begin and end where the middle of the knob does.
fn track(ui: &mut Ui, r: Rect, cap: f32, stops: &[Hex]) {
    let dpr = ui.d.text.dpr;
    let at = |i: usize| ((r.x + cap + (r.w - 2.0 * cap) * i as f32 / (stops.len() - 1) as f32) * dpr).round() / dpr;
    let round = r.h / 2.0;
    ui.d.b(r.x, r.y, 2.0 * cap, r.h, rgb(stops[0]), 1.0, round);
    ui.d.b(r.right() - 2.0 * cap, r.y, 2.0 * cap, r.h, rgb(stops[stops.len() - 1]), 1.0, round);
    for i in 1..stops.len() {
        ui.d.across(rect(at(i - 1), r.y, at(i) - at(i - 1), r.h), rgb(stops[i - 1]), rgb(stops[i]));
    }
    ui.d.ring(r.x, r.y, r.w, r.h, BLACK, 0.1, round, 1.0);
}
/// A knob or a marker that shows the color it stands for.
fn marker(ui: &mut Ui, x: f32, y: f32, size: f32, c: Hex) {
    ui.d.soft(x - size / 2.0, y - size / 2.0 + 1.5, size, size, BLACK, 0.4, size / 2.0, 5.0);
    ui.d.dot(x, y, size, WHITE, 1.0);
    ui.d.dot(x, y, size - 6.0, rgb(c), 1.0);
    ui.d.ring(x - size / 2.0 + 3.0, y - size / 2.0 + 3.0, size - 6.0, size - 6.0, BLACK, 0.18, size / 2.0 - 3.0, 1.0);
}
/// A yes or a no with a word.
fn judged(ui: &mut Ui, x: f32, y: f32, ok: bool, s: &str) -> f32 {
    let th = ui.th;
    ui.d.icon(if ok { Icon::Check } else { Icon::Close }, x + 6.0, y, if ok { 13.0 } else { 10.0 }, if ok { th.good } else { th.bad() }, 1.0);
    ui.d.text(s, x + 17.0, y, 11.5, 500, th.ink, if ok { 1.0 } else { INK2 }) + 17.0
}
fn says(ratio: f64, passes: bool) -> &'static str {
    match ratio {
        r if r >= 7.0 => "Very easy to read",
        r if r >= 4.5 => if passes { "Easy to read" } else { "Easy, but not extra clear" },
        r if r >= 3.0 => if passes { "Clear as large text" } else { "Only clear when large" },
        _ => "Hard to read",
    }
}
/// A name in letters that can be read on the color.
fn on(c: Hex) -> Rgb {
    rgb(color::label_on(c))
}

impl App {
    /* ───────── what is chosen ───────── */

    /// 0 the color, 1 the text, 2 its background.
    pub fn color_at(&self, st: u8) -> Hex {
        Hex::of(match st { 0 => self.set.color.main, 1 => self.set.color.pair[0], _ => self.set.color.pair[1] })
    }
    pub fn set_color(&mut self, st: u8, c: Hex) {
        match st {
            0 => self.set.color.main = c.num(),
            1 => self.set.color.pair[0] = c.num(),
            _ => self.set.color.pair[1] = c.num(),
        }
    }
    /// So that there is a way back to the color as it is now.
    pub fn keep_color(&mut self) {
        let now = self.set.color.main;
        if self.pad.past.last() != Some(&now) {
            self.pad.past.push(now);
        }
        if self.pad.past.len() > 100 {
            self.pad.past.remove(0);
        }
    }
    /// Another color was chosen, by a press or by its name.
    pub fn take_color(&mut self, st: u8, c: Hex) {
        if st == 0 && c != self.color_at(0) {
            self.keep_color();
        }
        self.set_color(st, c);
    }
    fn can_go_back(&self) -> bool {
        self.pad.past.iter().any(|p| *p != self.set.color.main)
    }
    fn stand(&mut self) -> (Hsb, f64, [f64; 4]) {
        let c = self.color_at(0);
        let p = &mut self.pad;
        if p.hsb_of != c {
            (p.hsb, p.warm, p.hsb_of) = (color::to_hsb_near(c, p.hsb), 0.0, c);
        }
        if p.inks_of != c {
            (p.inks, p.inks_of) = (color::to_cmyk(c), c);
        }
        (p.hsb, p.warm, p.inks)
    }
    fn held(&mut self) -> [Lch; 2] {
        for i in 0..2 {
            let c = self.color_at(i as u8 + 1);
            if self.pad.held_of[i] != c {
                (self.pad.held[i], self.pad.held_of[i]) = (color::to_lch(c), c);
            }
        }
        self.pad.held
    }
    /// The color where slider `i` stands at `v`.
    fn mixed(&mut self, i: usize, v: f64) -> Hex {
        let (mut p, mut warm, mut inks) = self.stand();
        match i { 0 => p.h = v, 1 => p.s = v, 2 => p.b = v, 3 => warm = v, _ => inks[i - 4] = v }
        if i < 4 { color::warmed(p, warm) } else { color::from_cmyk(inks) }
    }
    fn slider_value(&mut self, i: usize) -> f64 {
        let (p, warm, inks) = self.stand();
        match i { 0 => p.h, 1 => p.s, 2 => p.b, 3 => warm, _ => inks[i - 4] }
    }
    pub fn color_level(&mut self, st: u8, k: Key) -> f32 {
        if k == Key::ColorLight {
            return self.held()[st as usize].l as f32;
        }
        let (_, lo, hi, _) = SLIDERS[st as usize];
        ((self.slider_value(st as usize) - lo) / (hi - lo)) as f32
    }
    pub fn slide_color(&mut self, st: u8, k: Key, v: f32) {
        if k == Key::ColorLight {
            let i = st as usize;
            let mut h = self.held()[i];
            h.l = (v as f64 * 100.0).round() / 100.0;
            let c = color::from_lch(h);
            (self.pad.held[i], self.pad.held_of[i]) = (h, c);
            return self.set_color(st + 1, c);
        }
        let i = st as usize;
        let (_, lo, hi, _) = SLIDERS[i];
        let v = (lo + (hi - lo) * v as f64).round();
        let c = self.mixed(i, v);
        let p = &mut self.pad;
        match i { 0 => p.hsb.h = v, 1 => p.hsb.s = v, 2 => p.hsb.b = v, 3 => p.warm = v, _ => p.inks[i - 4] = v }
        if i < 4 { p.hsb_of = c } else { p.inks_of = c }
        self.set_color(0, c);
    }
    /// A place on the wheel, from its middle and in parts of its half width.
    pub fn turn_wheel(&mut self, r: Rect, x: f32, y: f32) {
        let (cx, cy) = r.mid();
        let (x, y) = ((x - cx) as f64, (cy - y) as f64);
        let b = self.stand().0.b.max(40.0);
        let p = Hsb { h: y.atan2(x).to_degrees().rem_euclid(360.0), s: (x.hypot(y) / (r.w / 2.0 - MARGIN) as f64 * 100.0).min(100.0), b };
        let c = color::from_hsb(p);
        (self.pad.hsb, self.pad.warm, self.pad.hsb_of) = (p, 0.0, c);
        self.set_color(0, c);
    }
    pub fn color_run(&mut self, op: ColorOp) {
        match op {
            ColorOp::Take(st, c) => {
                self.end_typing();
                self.take_color(st, Hex::of(c));
            }
            ColorOp::Open(c) => {
                self.take_color(0, Hex::of(c));
                self.run(Op::Open(Tool::Color));
                self.pick_tab(0);
            }
            ColorOp::Back => {
                while let Some(c) = self.pad.past.pop() {
                    if c != self.set.color.main {
                        self.set.color.main = c;
                        break;
                    }
                }
            }
            ColorOp::Copy(c) => {
                let c = Hex::of(c);
                self.copy_words(c.to_string(), format!("{c} was copied."));
                // in the library a press only copies, so this is the way on
                if self.set.color.tab == 3 && let Some(t) = &mut self.toast {
                    t.op = Some(("Open in Color", Op::Color(ColorOp::Open(c.num()))));
                }
            }
            ColorOp::CopyCode(i) => {
                if let Some((name, s)) = color::codes(self.color_at(0)).into_iter().nth(i as usize) {
                    self.copy_words(s, format!("The {name} code was copied."));
                }
            }
            ColorOp::CopyExport => {
                let s = self.export_text();
                if !s.is_empty() {
                    self.copy_words(s, "The code was copied.".into());
                }
            }
            ColorOp::Check => {
                self.set.color.pair[0] = self.set.color.main;
                self.pick_tab(1);
            }
            ColorOp::Swap => self.set.color.pair.swap(0, 1),
            ColorOp::Fix => {
                let (pair, goal) = (self.set.color.pair, GOALS[self.set.color.goal as usize % 3].1);
                let now = pair.map(Hex::of);
                if color::contrast(now[0], now[1]) < goal {
                    let h = color::adjust(self.held(), self.set.color.side as usize & 1, goal);
                    let c = h.map(color::from_lch);
                    (self.pad.held, self.pad.held_of) = (h, c);
                    self.set.color.pair = c.map(Hex::num);
                    self.pad.fixed = Some([pair, self.set.color.pair]);
                } else if let Some([from, to]) = self.pad.fixed.take() && to == pair {
                    self.set.color.pair = from;
                }
            }
            ColorOp::Picture => self.wants.push(Want::Files(Ask::Picture)),
            ColorOp::Spot(i) => {
                if let Some(s) = self.pad.photo.as_ref().and_then(|p| p.0.palette.get(i as usize).copied()) {
                    self.take_color(0, s.hex);
                    self.pad.spot = Some(s);
                }
            }
        }
    }
    fn copy_words(&mut self, s: String, say: String) {
        self.wants.push(Want::CopyText(s));
        self.tell(say);
    }
    pub fn pick_tab(&mut self, i: u8) {
        self.set.color.tab = i;
        (self.scroll, self.pad.aim) = (0.0, None);
        self.cards.clear();
        self.end_typing();
    }
    /// The best guess while a name is typed.
    pub fn guess(&self, s: &str) -> Option<Hex> {
        if s.trim().is_empty() { None } else { color::read(s).or_else(|| color::search(s).0.first().map(|n| n.hex)) }
    }

    /* ───────── a picture ───────── */

    pub fn open_photo(&mut self, p: std::path::PathBuf) {
        self.pad.photo_no += 1;
        (self.pad.opening, self.pad.photo_bad) = (true, None);
        self.pick_tab(2);
        self.crew.photo(self.pad.photo_no, p);
        self.poke();
    }
    pub fn photo_read(&mut self, r: Res<Photo>) {
        self.pad.opening = false;
        match r {
            Ok(p) => {
                let old = self.pad.photo.take().map(|p| p.1);
                self.free(old);
                let t = self.tex(&p.small);
                if let Some(s) = p.palette.first().copied() {
                    self.take_color(0, s.hex);
                    self.pad.spot = Some(s);
                }
                self.pad.photo = Some((p, t));
            }
            Err(e) => self.pad.photo_bad = Some(e),
        }
    }
    /// The pointer is somewhere else, or over the picture at a place of it; `pick` takes the color there.
    pub fn aim(&mut self, at: Option<(Rect, f32, f32)>, pick: bool) {
        let (Some((r, x, y)), Some((p, _))) = (at, &self.pad.photo) else {
            self.pad.aim = None;
            return;
        };
        let (u, v) = (((x - r.x) / r.w).clamp(0.0, 1.0), ((y - r.y) / r.h).clamp(0.0, 1.0));
        let px = pixels(&p.px);
        let (fx, fy) = (u as f64 * px.w as f64, v as f64 * px.h as f64);
        let around = px.around(fx, fy, CELLS);
        let c = around[CELLS * CELLS / 2];
        // each cell of the lens is drawn ten pixels wide, with the edges left sharp
        let big = RgbaImage::from_fn(CELLS as u32 * 20, CELLS as u32 * 20, |x, y| match around[(y / 20) as usize * CELLS + (x / 20) as usize] {
            Some(Hex([r, g, b])) => image::Rgba([r, g, b, 255]),
            None => { let v = if (x / 10 + y / 10) % 2 == 0 { 205 } else { 235 }; image::Rgba([v, v, v, 255]) }
        });
        let big = DynamicImage::ImageRgba8(big);
        self.pad.lens = Some(match self.pad.lens { Some(t) => self.put(t.id, &big), None => self.tex(&big) });
        self.pad.aim = Some((u, v, c));
        if pick && let Some(hex) = c {
            self.set_color(0, hex);
            self.pad.spot = Some(Spot { hex, x: fx, y: fy });
        }
        self.poke();
    }
    /// What the graphics chip has to get again.
    pub fn color_photos(&mut self) {
        if let Some((t, i)) = self.pad.photo.as_ref().map(|p| (p.1, p.0.small.clone())) {
            self.put(t.id, &i);
        }
        (self.pad.wheels, self.pad.lens, self.pad.aim) = (None, None, None);
    }
    /// The pictures of the wheels are made when they are first needed.
    pub fn need_wheels(&mut self) {
        if self.pad.wheels.is_none() {
            let [a, b] = wheels();
            self.pad.wheels = Some([self.tex(&a), self.tex(&b)]);
        }
    }

    /* ───────── pages ───────── */

    pub fn draw_color(&mut self, ui: &mut Ui) {
        self.pad.hint = None;
        let about = Tool::Color.about();
        let mut p = self.column(1020.0, 20.0);
        heading(ui, &mut p, about.name, about.sub);
        let r = p.row(34.0);
        self.segments(ui, rect(r.x, r.y, r.w.min(620.0), 34.0), 0, Key::ColorTab, TABS);
        match self.set.color.tab {
            0 => self.color_page(ui, &mut p),
            1 => self.contrast_page(ui, &mut p),
            2 => self.image_page(ui, &mut p),
            3 => self.library_page(ui, &mut p),
            _ => self.export_page(ui, &mut p),
        }
        self.finish(&p);
    }
    /// A place to type a code or a name, with the color in front of it.
    fn color_field(&mut self, ui: &mut Ui, r: Rect, st: u8) {
        let c = self.color_at(st);
        ui.d.dot(r.x + r.h / 2.0, r.y + r.h / 2.0, r.h - 6.0, rgb(c), 1.0);
        ui.d.ring(r.x + 3.0, r.y + 3.0, r.h - 6.0, r.h - 6.0, ui.th.ink, 0.22, r.h / 2.0 - 3.0, 1.0);
        let f = rect(r.x + r.h + 6.0, r.y, r.w - r.h - 6.0, r.h);
        self.input_at(ui, f, st, Key::ColorCode, "Code or name", "");
        if self.typing == Some((st, Key::ColorCode)) && let Some(t) = self.fields.get(&(st, Key::ColorCode)).map(|f| f.text.clone()) && !t.trim().is_empty() && t != c.to_string() {
            let list: Vec<_> = color::search(&t).0.into_iter().take(5).map(|n| (n.name, n.hex)).collect();
            self.pad.hint = Some((st, f, list)).filter(|h| !h.2.is_empty());
        }
    }
    /// The names that fit what is typed, over everything else.
    pub fn draw_hint(&mut self, ui: &mut Ui) {
        let Some((st, at, list)) = self.pad.hint.take().filter(|_| self.view == View::Tool(Tool::Color)) else { return };
        let th = ui.th;
        let (w, h) = (at.w.max(250.0), list.len() as f32 * 32.0 + 12.0);
        let y = if at.bottom() + h + 14.0 < self.h { at.bottom() + 6.0 } else { at.y - h - 6.0 };
        let r = rect(at.x.min(self.w - w - 8.0), y, w, h);
        ui.d.glass(&[Melt { r, round: 16.0, frost: 1.0, tint: [th.panel[0], th.panel[1], th.panel[2], 0.86] }], PANEL, &th, gfx_look());
        ui.zone(r, Act::Wall, "");
        for (i, (name, c)) in list.iter().enumerate() {
            let b = rect(r.x + 6.0, r.y + 6.0 + i as f32 * 32.0, w - 12.0, 32.0);
            let act = Act::Do(Op::Color(ColorOp::Take(st, c.num())));
            let (hv, _) = ui.feel(act);
            ui.d.fill(b, th.accent, 0.18 * hv, 10.0);
            ui.d.dot(b.x + 17.0, b.y + 16.0, 20.0, rgb(*c), 1.0);
            ui.d.ring(b.x + 7.0, b.y + 6.0, 20.0, 20.0, th.ink, 0.2, 10.0, 1.0);
            ui.d.fit(name, b.x + 36.0, b.y + 16.0, b.w - 112.0, 13.0, 500, th.ink, 1.0);
            ui.d.num(&c.to_string(), b.right() - 10.0, b.y + 16.0, 11.5, 400, th.ink, INK2, 1.0);
            ui.zone(b, act, "");
        }
    }
    /// The code in large letters on the color itself, with its nearest name.
    fn hero(&mut self, ui: &mut Ui, p: &mut Pen, h: f32) {
        let c = self.color_at(0);
        let r = p.row(h);
        ui.d.fill(r, rgb(c), 1.0, 14.0);
        ui.d.ring(r.x, r.y, r.w, r.h, ui.th.ink, 0.12, 14.0, 1.0);
        let ink = on(c);
        let w = ui.d.num(&c.to_string(), r.x + 22.0, r.y + 40.0, 34.0, 700, ink, 1.0, 0.0);
        let act = Act::Do(Op::Color(ColorOp::Copy(c.num())));
        let (hv, _) = ui.feel(act);
        ui.d.icon(Icon::Paste, r.x + w + 44.0, r.y + 40.0, 20.0, ink, mix(0.35, 1.0, hv));
        ui.zone(rect(r.x + 14.0, r.y + 14.0, w + 52.0, 52.0), act, "Copy code");
        if self.can_go_back() {
            let b = rect(r.right() - 50.0, r.y + 14.0, 36.0, 36.0);
            let act = Act::Do(Op::Color(ColorOp::Back));
            let (hv, k) = ui.feel(act);
            ui.d.dot(b.x + 18.0, b.y + 18.0, 34.0 * k, ink, mix(0.1, 0.2, hv));
            ui.d.icon_k(Icon::Left, b.x + 17.0, b.y + 18.0, 17.0, k, ink, 1.0);
            ui.zone(b, act, "The color before this one");
        }
        let (n, how) = color::called(c);
        let y = r.bottom() - 28.0;
        if how.is_empty() {
            ui.d.fit(n.name, r.x + 22.0, y, r.w - 44.0, 15.0, 600, ink, 1.0);
        } else {
            let x = r.x + 22.0 + ui.d.text(how, r.x + 22.0, y, 14.0, 500, ink, 0.85) + 8.0;
            let w = ui.d.text.width(n.name, 13.5, 600) + 40.0;
            let act = Act::Do(Op::Color(ColorOp::Take(0, n.hex.num())));
            let (hv, _) = ui.feel(act);
            let b = rect(x, y - 15.0, w, 30.0);
            ui.d.fill(b, ink, mix(0.1, 0.2, hv), 15.0);
            ui.d.dot(x + 16.0, y, 18.0, rgb(n.hex), 1.0);
            ui.d.ring(x + 7.0, y - 9.0, 18.0, 18.0, ink, 0.5, 9.0, 1.0);
            ui.d.text(n.name, x + 30.0, y, 13.5, 600, ink, 1.0);
            ui.zone(b, act, "Use this color");
        }
    }
    /// Every code, which a press copies.
    fn codes(&mut self, ui: &mut Ui, p: &mut Pen) {
        let th = ui.th;
        for (i, (name, s)) in color::codes(self.color_at(0)).iter().enumerate() {
            if i > 0 {
                p.near(0.0);
            }
            let r = p.row(32.0);
            let act = Act::Do(Op::Color(ColorOp::CopyCode(i as u8)));
            let (hv, _) = ui.feel(act);
            let b = rect(r.x - 10.0, r.y, r.w + 20.0, r.h);
            ui.d.fill(b, th.ink, th.f1 * hv, 10.0);
            ui.d.text(name, r.x, r.y + 16.0, 12.0, 500, th.ink, INK2);
            ui.d.fit(s, r.x + 82.0, r.y + 16.0, r.w - 110.0, 13.0, 500, th.ink, 1.0);
            ui.d.icon(Icon::Paste, r.right() - 8.0, r.y + 16.0, 15.0, th.ink, mix(0.3, 1.0, hv));
            ui.zone(b, act, "Copy code");
        }
        small(ui, p, "CMYK is an estimate. Ask your print shop for a proof.");
    }

    fn color_page(&mut self, ui: &mut Ui, p: &mut Pen) {
        let side = 318.0;
        let mut q = Pen::new(p.x, p.row(0.0).y, p.w - side - 20.0, 20.0);
        let mut s = Pen::new(p.x + p.w - side, q.y, side, 20.0);
        self.card(ui, &mut q, 18.0, 16.0, |a, ui, p| {
            a.hero(ui, p, 138.0);
            let r = p.row(36.0);
            a.color_field(ui, r, 0);
            a.codes(ui, p);
        });
        self.card(ui, &mut s, 22.0, 15.0, |a, ui, p| a.adjust_card(ui, p));
        self.card(ui, &mut q, 22.0, 14.0, |a, ui, p| {
            let r = p.row(24.0);
            ui.d.text("Contrast", r.x, r.y + 12.0, 14.0, 600, ui.th.ink, 1.0);
            soft_right(ui, r.right(), r.y + 12.0, None, "Check with another color", Act::Do(Op::Color(ColorOp::Check)), "");
            let w = (p.w - 14.0) / 2.0;
            let r = p.row(if w > 225.0 { 118.0 } else { 138.0 });
            for (i, (back, name)) in [(Hex::WHITE, "On white"), (Hex::BLACK, "On black")].into_iter().enumerate() {
                a.contrast_tile(ui, rect(r.x + i as f32 * (w + 14.0), r.y, w, r.h), back, name);
            }
        });
        p.y = q.y.max(s.y);
        let c = self.color_at(0);
        self.card(ui, p, 22.0, 18.0, |_, ui, p| {
            for (name, v) in [("Tints", color::tints(c)), ("Shades", color::shades(c)), ("Tones", color::tones(c))] {
                title(ui, p, name);
                p.near(8.0);
                let r = p.row(64.0);
                strip(ui, r, &v, c, 42.0);
            }
        });
        self.card(ui, p, 22.0, 18.0, |a, ui, p| a.related_card(ui, p));
    }
    fn adjust_card(&mut self, ui: &mut Ui, p: &mut Pen) {
        let th = ui.th;
        title(ui, p, "Adjust");
        let c = self.color_at(0);
        let (place, ..) = self.stand();
        let size = 208.0;
        let r = p.row(size);
        let w = rect(r.x + (r.w - size) / 2.0, r.y, size, size);
        if let Some([t, _]) = self.pad.wheels {
            ui.d.photo(t.id, w, [0.0, 0.0, 1.0, 1.0], size / 2.0, 1.0);
        }
        // as bright as the color itself, so that a press gives what is seen there
        ui.d.fill(w, BLACK, 1.0 - place.b.max(40.0) as f32 / 100.0, size / 2.0);
        ui.d.ring(w.x, w.y, size, size, BLACK, 0.12, size / 2.0, 1.0);
        ui.zone(w, Act::Wheel, "");
        // temperature moves the color away from the place that the sliders show
        let spot = if self.pad.warm == 0.0 { place } else { color::to_hsb_near(c, place) };
        let (cx, cy) = w.mid();
        let (far, turn) = ((size / 2.0 - MARGIN) * spot.s as f32 / 100.0, (spot.h as f32).to_radians());
        marker(ui, cx + far * turn.cos(), cy - far * turn.sin(), 24.0, c);
        icon_button(ui, r.right() - 12.0, r.bottom() - 15.0, Icon::Again, 16.0, Act::Do(Op::Color(ColorOp::Take(0, 0xFFFFFF))), 0.8, "Reset to white");
        self.segment_row(ui, p, "", 0, Key::ColorInks, &[(0, "Basic"), (1, "CMYK for print")]);
        for i in if self.set.color.inks { 4..8 } else { 0..4 } {
            let (name, lo, hi, n) = SLIDERS[i];
            let stops: Vec<Hex> = (0..n).map(|k| self.mixed(i, lo + (hi - lo) * k as f64 / (n - 1) as f64)).collect();
            let v = self.slider_value(i).round() + 0.0;
            let words = match i { 0 => format!("{v}°"), 3 if v > 0.0 => format!("+{v}"), 3 => format!("{v}").replace('-', "−"), _ => format!("{v}%") };
            let r = p.row(26.0);
            ui.d.text(name, r.x, r.y + 13.0, 12.5, 400, th.ink, 1.0);
            ui.d.num(&words, r.right(), r.y + 13.0, 12.0, 600, th.ink, 1.0, 1.0);
            let t = rect(r.x + 84.0, r.y, r.w - 84.0 - 46.0, 26.0);
            track(ui, rect(t.x, t.y + 6.0, t.w, 14.0), 10.0, &stops);
            let x = t.x + 10.0 + ((v - lo) / (hi - lo)) as f32 * (t.w - 20.0);
            marker(ui, x, t.y + 13.0, 22.0, c);
            ui.zone(t, Act::Slide(i as u8, Key::ColorMix), "");
        }
    }
    fn contrast_tile(&mut self, ui: &mut Ui, r: Rect, back: Hex, name: &str) {
        let c = self.color_at(0);
        let th = ui.th;
        let ratio = color::contrast(c, back);
        let b = rect(r.x, r.y, r.w, 62.0);
        ui.d.fill(b, rgb(back), 1.0, 12.0);
        ui.d.ring(b.x, b.y, b.w, b.h, th.ink, 0.14, 12.0, 1.0);
        ui.d.text("Aa", b.x + 16.0, b.y + 31.0, 28.0, 700, rgb(c), 1.0);
        ui.d.text_at(name, b.right() - 14.0, b.y + 31.0, 12.5, 500, rgb(c), 1.0, 1.0);
        let w = ui.d.num(&format!("{}:1", color::ratio_words(ratio)), r.right(), r.y + 82.0, 14.0, 600, th.ink, 1.0, 1.0);
        ui.d.fit(if ratio >= 7.0 { "Very easy to read" } else if ratio >= 4.5 { "Easy to read" } else if ratio >= 3.0 { "Large text only" } else { "Hard to read" }, r.x, r.y + 82.0, r.w - w - 10.0, 13.0, 600, th.ink, 1.0);
        let mut x = r.x;
        for (i, (s, need)) in [("Body text", 4.5), ("Headings", 3.0), ("Icons", 3.0)].into_iter().enumerate() {
            let y = r.y + 108.0 + if x - r.x + ui.d.text.width(s, 11.5, 500) + 17.0 > r.w && i > 0 { x = r.x; 20.0 } else { 0.0 };
            x += judged(ui, x, y, ratio >= need, s) + 13.0;
        }
    }
    fn related_card(&mut self, ui: &mut Ui, p: &mut Pen) {
        let c = self.color_at(0);
        let hue = color::to_hsb(c).h as f32;
        title(ui, p, "Related colors");
        p.near(5.0);
        let all = color::related(c);
        small(ui, p, if all.is_some() { "Colors that go well together, by where they sit on the color wheel. The large dot is your color. Press a color to use it, or its code to copy it." } else { "No related hues for a neutral color. Black, white and gray sit in the middle of the color wheel." });
        // name, words, colors, and where the dots are: degrees from the color, and how far out
        type Cell = (&'static str, &'static str, Vec<Hex>, Vec<(f32, f32, Hex)>);
        let mut cells: Vec<Cell> = vec![];
        for (h, v) in color::HARMONIES.iter().zip(all.iter().flatten()) {
            cells.push((h.name, h.about, v.clone(), h.turns.iter().zip(v).map(|(t, c)| (*t as f32, 1.0, *c)).collect()));
        }
        let mono = color::monochromatic(c);
        let rest = mono.iter().filter(|m| **m != c).zip([0.64, 0.43, 0.21, 0.0]).map(|(c, far)| (0.0, far, *c));
        let dots = if all.is_some() { [(0.0, 1.0, c)].into_iter().chain(rest).collect() } else { vec![] };
        cells.push(("Monochromatic", "One hue from light to dark. Calm, and it always fits.", mono, dots));
        cells.push(("Inverse", "Like a photo negative. Unlike complementary, it turns light colors dark.", vec![color::inverse(c)], vec![]));
        let n = if p.w > 640.0 { 2 } else { 1 };
        for row in cells.chunks(n) {
            let r = p.row(146.0);
            let w = (r.w - 24.0 * (n - 1) as f32) / n as f32;
            for (k, (name, about, colors, dots)) in row.iter().enumerate() {
                let b = rect(r.x + k as f32 * (w + 24.0), r.y, w, r.h);
                let left = if dots.is_empty() { 0.0 } else { 84.0 };
                if let (Some([_, t]), false) = (self.pad.wheels, dots.is_empty()) {
                    small_wheel(ui, rect(b.x, b.y, 70.0, 70.0), t, hue, dots, *name == "Analogous");
                }
                ui.d.text(name, b.x + left, b.y + 14.0, 13.5, 600, ui.th.ink, 1.0);
                for (i, l) in ui.wrap(about, w - left, 11.5, 400).iter().take(3).enumerate() {
                    ui.d.text(l, b.x + left, b.y + 33.0 + i as f32 * 16.0, 11.5, 400, ui.th.ink, INK2);
                }
                strip(ui, rect(b.x, b.y + 80.0, w, 66.0), colors, c, 44.0);
            }
        }
    }

    fn contrast_page(&mut self, ui: &mut Ui, p: &mut Pen) {
        let [text, back] = self.set.color.pair.map(Hex::of);
        let (name, need, level, rule) = GOALS[self.set.color.goal as usize % 3];
        let side = self.set.color.side as usize & 1;
        let ratio = color::contrast(text, back);
        let passes = ratio >= need;
        let held = self.held();
        let fixed = if passes { None } else { Some(color::adjust(held, side, need).map(color::from_lch)) };
        let undo = self.pad.fixed.filter(|f| passes && f[1] == self.set.color.pair).map(|f| f[0].map(Hex::of));
        let limits = color::limits(held[side], [back, text][side], need);
        self.card(ui, p, 18.0, 18.0, |a, ui, p| {
            let th = ui.th;
            let r = p.row(168.0);
            ui.d.fill(r, rgb(back), 1.0, 14.0);
            ui.d.ring(r.x, r.y, r.w, r.h, th.ink, 0.14, 14.0, 1.0);
            let c = rgb(text);
            ui.d.fit("Can you read this?", r.x + 24.0, r.y + 38.0, r.w - 48.0, 28.0, 700, c, 1.0);
            for (i, l) in ui.wrap("Good contrast keeps text clear for everyone: in bright sun, on an old screen or with tired eyes.", r.w - 48.0, 14.0, 400).iter().take(2).enumerate() {
                ui.d.text(l, r.x + 24.0, r.y + 70.0 + i as f32 * 20.0, 14.0, 400, c, 1.0);
            }
            let w = ui.d.text.width("Filled button", 12.5, 600) + 30.0;
            ui.d.b(r.x + 24.0, r.bottom() - 50.0, w, 32.0, c, 1.0, 16.0);
            ui.d.text("Filled button", r.x + 39.0, r.bottom() - 34.0, 12.5, 600, rgb(back), 1.0);
            let x = r.x + 24.0 + w + 10.0;
            let w = ui.d.text.width("Button", 12.5, 600) + 30.0;
            ui.d.ring(x, r.bottom() - 50.0, w, 32.0, c, 1.0, 16.0, 1.5);
            ui.d.text("Button", x + 15.0, r.bottom() - 34.0, 12.5, 600, c, 1.0);
            ui.d.icon(Icon::Starred, x + w + 24.0, r.bottom() - 34.0, 21.0, c, 1.0);

            // the two colors, and the button that swaps them
            let r = p.row(62.0);
            let w = (r.w - 64.0) / 2.0;
            for (i, name) in ["Text", "Background"].into_iter().enumerate() {
                let b = rect(r.x + i as f32 * (w + 64.0), r.y, w, r.h);
                ui.d.text(name, b.x, b.y + 9.0, 12.5, 500, th.ink, 1.0);
                let act = Act::Do(Op::Color(ColorOp::Open([text, back][i].num())));
                let (hv, _) = ui.feel(act);
                ui.d.text_at("Open in Color", b.right(), b.y + 9.0, 12.0, 500, th.accent, mix(0.85, 1.0, hv), 1.0);
                ui.zone(rect(b.right() - 90.0, b.y - 4.0, 90.0, 24.0), act, "");
                a.color_field(ui, rect(b.x, b.y + 26.0, w, 36.0), i as u8 + 1);
            }
            ui.button(rect(r.x + w + 15.0, r.y + 27.0, 34.0, 34.0), Icon::Cycle, 17.0, Act::Do(Op::Color(ColorOp::Swap)), true, 1.0, "Swap");
        });

        let (wide, y) = (p.w, p.row(0.0).y);
        let mut q = Pen::new(p.x, y, (wide - 20.0) / 2.0, 20.0);
        let mut s = Pen::new(p.x + q.w + 20.0, y, q.w, 20.0);
        self.card(ui, &mut q, 22.0, 14.0, |a, ui, p| {
            let th = ui.th;
            title(ui, p, "Goal");
            a.segment_row(ui, p, "", 0, Key::ColorGoal, &[(0, GOALS[0].0), (1, GOALS[1].0), (2, GOALS[2].0)]);
            p.near(8.0);
            let r = p.row(16.0);
            for (i, g) in GOALS.iter().enumerate() {
                let w = ui.d.text.width(&format!("{}:1", g.1), 11.5, 500) + 17.0;
                judged(ui, r.x + r.w / 3.0 * (i as f32 + 0.5) - w / 2.0, r.y + 8.0, ratio >= g.1, &format!("{}:1", g.1));
            }
            line(ui, p);
            let r = p.row(28.0);
            let w = ui.d.num(&format!("{}:1", color::ratio_words(ratio)), r.right(), r.y + 14.0, 22.0, 700, th.ink, 1.0, 1.0);
            let (icon, c) = if passes { (Icon::Check, th.good) } else if ratio >= 3.0 { (Icon::Alert, th.busy) } else { (Icon::Close, th.bad()) };
            ui.d.icon(icon, r.x + 9.0, r.y + 14.0, 17.0, c, 1.0);
            ui.d.fit(says(ratio, passes), r.x + 26.0, r.y + 14.0, r.w - w - 36.0, 16.0, 600, c, 1.0);
            let more = match &fixed {
                Some(f) if limits == (None, None) => match (f[side] == [text, back][side], side) {
                    (false, _) => " No single change can reach that, so Auto adjust changes both colors.",
                    (_, 0) => " No text color can reach that on this background, so Auto adjust changes the background.",
                    _ => " No background can reach that behind this text, so Auto adjust changes the text.",
                },
                _ => "",
            };
            small(ui, p, &format!("{rule} at least {need}:1 (WCAG {level}).{more}"));
        });
        self.card(ui, &mut s, 22.0, 14.0, |_, ui, p| {
            let th = ui.th;
            let pairs: Vec<(&str, [Hex; 2])> = match (&fixed, undo) {
                (Some(f), _) => vec![("Before", [text, back]), ("After", *f)],
                (_, Some(u)) => vec![("Before", u), ("After", [text, back])],
                _ => vec![("Now", [text, back])],
            };
            let r = p.row(122.0);
            let w = (r.w - 14.0 * (pairs.len() - 1) as f32) / pairs.len() as f32;
            for (i, (what, [t, b])) in pairs.iter().enumerate() {
                let x = r.x + i as f32 * (w + 14.0);
                let v = color::contrast(*t, *b);
                ui.d.text(what, x, r.y + 9.0, 12.5, 600, th.ink, 1.0);
                let box_ = rect(x, r.y + 24.0, w, 52.0);
                ui.d.fill(box_, rgb(*b), 1.0, 12.0);
                ui.d.ring(x, box_.y, w, 52.0, th.ink, 0.14, 12.0, 1.0);
                let size = if need == 3.0 { 20.0 } else { 15.0 };
                let words = ui.d.short("Sample text", w - 16.0, size, 500).into_owned();
                ui.d.text_at(&words, x + w / 2.0, box_.y + 26.0, size, 500, rgb(*t), 1.0, 0.5);
                judged(ui, x, r.y + 90.0, v >= need, &format!("{}:1", color::ratio_words(v)));
                ui.d.fit(&format!("{t} on {b}"), x, r.y + 108.0, w, 11.0, 400, th.ink, INK2);
            }
            let r = p.row(36.0);
            if fixed.is_some() || undo.is_some() {
                let act = Act::Do(Op::Color(ColorOp::Fix));
                main_button(ui, rect(r.x, r.y, r.w, 36.0), if undo.is_some() { Icon::Again } else { Icon::Sparkles }, if undo.is_some() { "Undo" } else { "Auto adjust" }, act, true, "");
            } else {
                ui.d.text_at("Nothing to adjust", r.x + r.w / 2.0, r.y + 18.0, 13.0, 500, th.ink, INK2, 0.5);
            }
        });
        p.y = q.y.max(s.y);
        self.card(ui, p, 22.0, 14.0, |a, ui, p| {
            let th = ui.th;
            title(ui, p, "How it works");
            p.near(4.0);
            small(ui, p, &format!("Text is easy to read when it is much darker or much lighter than its background. Drag the circle to see where it is clear enough for {}.", name.to_lowercase()));
            a.segment_row(ui, p, "Change", 0, Key::ColorSide, &[(0, "Text"), (1, "Background")]);
            let r = p.row(86.0);
            let h = held[side];
            let (knob, room) = (28.0, r.w - 28.0);
            // the lines are half a knob further, so a color passes exactly when the whole knob is in a clear part
            let from = limits.0.map_or(0.0, |l| knob + room * l as f32);
            let to = limits.1.map_or(r.w, |l| room * l as f32);
            for (x0, x1, clear) in [(0.0, from, true), (from, to, false), (to, r.w, true)] {
                if x1 - x0 < 2.0 {
                    continue;
                }
                let c = if clear { th.good } else { th.bad() };
                let (x, w) = (r.x + x0 + 1.5, x1 - x0 - 3.0);
                ui.d.b(x, r.y + 20.0, w, 3.0, c, 0.9, 1.5);
                let s = if clear { "Clear enough" } else if side == 0 { "Too close to the background" } else { "Too close to the text" };
                let s = if ui.d.text.width(s, 11.5, 500) + 20.0 > w { if clear { "" } else { "Too close" } } else { s };
                if w > 16.0 {
                    let tw = if s.is_empty() || ui.d.text.width(s, 11.5, 500) + 20.0 > w { 0.0 } else { ui.d.text.width(s, 11.5, 500) + 5.0 };
                    let x = x + (w - tw - 12.0) / 2.0;
                    ui.d.icon(if clear { Icon::Check } else { Icon::Close }, x + 6.0, r.y + 8.0, if clear { 13.0 } else { 10.0 }, c, 1.0);
                    if tw > 0.0 {
                        ui.d.text(s, x + 17.0, r.y + 8.0, 11.5, 500, th.ink, 1.0);
                    }
                }
            }
            let stops: Vec<Hex> = (0..13).map(|i| color::from_lch(Lch { l: i as f64 / 12.0, ..h })).collect();
            let t = rect(r.x, r.y + 30.0, r.w, knob);
            track(ui, rect(t.x, t.y + 4.0, t.w, knob - 8.0), knob / 2.0, &stops);
            marker(ui, t.x + knob / 2.0 + room * h.l as f32, t.y + knob / 2.0, knob, [text, back][side]);
            ui.zone(t, Act::Slide(side as u8, Key::ColorLight), "");
            // where the other one is
            let other = [back, text][side];
            let x = r.x + knob / 2.0 + room * color::to_lch(other).l as f32;
            ui.d.dot(x, r.y + 72.0, 14.0, rgb(other), 1.0);
            ui.d.ring(x - 7.0, r.y + 65.0, 14.0, 14.0, th.ink, 0.35, 7.0, 1.0);
            let s = ["Background", "Text"][side];
            let w = ui.d.text.width(s, 11.5, 500);
            ui.d.text(s, if x + 12.0 + w > r.right() { x - 12.0 - w } else { x + 12.0 }, r.y + 72.0, 11.5, 500, th.ink, INK2);
        });
    }

    fn image_page(&mut self, ui: &mut Ui, p: &mut Pen) {
        let bad = self.pad.photo_bad.clone();
        let Some((name, palette, t, size)) = self.pad.photo.as_ref().map(|(p, t)| (p.name.clone(), p.palette.clone(), *t, (p.px.width() as f32, p.px.height() as f32))) else {
            let busy = self.pad.opening;
            self.card(ui, p, 16.0, 14.0, |a, ui, p| {
                a.drop_area(ui, p, if busy { "Opening…" } else { "Pick colors from an image" }, "Drop or paste a photo, a screenshot or a logo", Icon::Photo, "Choose image");
                if let Some(b) = &bad {
                    signed(ui, p, Icon::Alert, b);
                }
            });
            return signed(ui, p, Icon::Lock, &format!("Your image stays on {HERE}. You get a palette of its main colors, and can press anywhere on it to pick one."));
        };
        let side = 300.0;
        let mut q = Pen::new(p.x, p.row(0.0).y, p.w - side - 20.0, 20.0);
        let mut s = Pen::new(p.x + p.w - side, q.y, side, 20.0);
        let now = self.color_at(0);
        self.card(ui, &mut q, 16.0, 14.0, |a, ui, p| {
            let th = ui.th;
            let h = (p.w * size.1 / size.0.max(1.0)).min((a.h - 290.0).max(260.0));
            let r = p.row(h);
            let b = inside(r, size.0, size.1);
            // what is transparent shows as squares
            ui.d.fill(b, [0.86; 3], 1.0, 8.0);
            ui.d.photo(t.id, b, [0.0, 0.0, 1.0, 1.0], 8.0, 1.0);
            ui.zone(b, Act::Picture, "");
            if let Some(s) = a.pad.spot.filter(|s| s.hex == now) {
                marker(ui, b.x + b.w * s.x as f32 / size.0, b.y + b.h * s.y as f32 / size.1, 20.0, s.hex);
            }
            let r = p.row(30.0);
            let label = if a.pad.opening { "Opening…" } else { "Change image" };
            let x = soft_right(ui, r.right(), r.y + 15.0, Some(Icon::Photo), label, Act::Do(Op::Color(ColorOp::Picture)), "");
            ui.d.fit(&name, r.x, r.y + 15.0, x - r.x - 8.0, 13.0, 500, th.ink, 1.0);
            small(ui, p, bad.as_deref().unwrap_or("Press or drag on the image to pick a color."));
        });
        self.card(ui, &mut s, 20.0, 12.0, |_, ui, p| {
            let th = ui.th;
            title(ui, p, "Palette");
            for (i, s) in palette.iter().enumerate() {
                p.near(if i == 0 { 10.0 } else { 4.0 });
                let r = p.row(36.0);
                let act = Act::Do(Op::Color(ColorOp::Spot(i as u8)));
                let (hv, _) = ui.feel(act);
                let b = rect(r.x - 8.0, r.y, r.w + 16.0, r.h);
                ui.d.fill(b, if s.hex == now { th.accent } else { th.ink }, if s.hex == now { 0.14 } else { th.f1 * hv }, 11.0);
                ui.d.fill(rect(r.x, r.y + 5.0, 40.0, 26.0), rgb(s.hex), 1.0, 8.0);
                ui.d.ring(r.x, r.y + 5.0, 40.0, 26.0, th.ink, 0.18, 8.0, 1.0);
                ui.d.fit(color::called(s.hex).0.name, r.x + 52.0, r.y + 18.0, r.w - 120.0, 13.0, 500, th.ink, 1.0);
                ui.d.num(&s.hex.to_string(), r.right(), r.y + 18.0, 11.5, 400, th.ink, INK2, 1.0);
                ui.zone(b, act, "");
            }
        });
        p.y = q.y.max(s.y);
        self.card(ui, p, 18.0, 14.0, |a, ui, p| {
            let r = p.row(28.0);
            ui.d.text("Picked color", r.x, r.y + 14.0, 14.0, 600, ui.th.ink, 1.0);
            soft_right(ui, r.right(), r.y + 14.0, None, "Open in Color", Act::Pick(0, Key::ColorTab, 0), "");
            a.hero(ui, p, 122.0);
            a.codes(ui, p);
        });
    }
    /// The colors under the pointer, much larger.
    pub fn draw_lens(&mut self, ui: &mut Ui) {
        if self.view != View::Tool(Tool::Color) || self.set.color.tab != 2 || self.menu.is_some() || self.sheet.is_some() {
            return;
        }
        let (Some((u, v, c)), Some(t)) = (self.pad.aim, self.pad.lens) else { return };
        let Some(z) = ui.zones.iter().find(|z| z.act == Act::Picture).map(|z| z.r) else { return };
        let (x, y) = (z.x + u * z.w, z.y + v * z.h);
        // above the place, or beside it where there is no room above
        let half = LENS / 2.0;
        let (mut cx, mut cy) = (x, y - half - 34.0);
        if cy - half < 12.0 {
            cy = (half + 12.0).max(y - 20.0);
            cx = if x + LENS + 40.0 < self.w { x + half + 30.0 } else { x - half - 30.0 };
        }
        let cx = cx.clamp(half + 10.0, self.w - half - 10.0);
        ui.d.soft(cx - half, cy - half + 5.0, LENS, LENS, BLACK, 0.4, half, 14.0);
        ui.d.dot(cx, cy, LENS + 14.0, WHITE, 1.0);
        ui.d.dot(cx, cy, LENS + 10.0, c.map_or([0.8; 3], rgb), 1.0);
        ui.d.photo(t.id, rect(cx - half, cy - half, LENS, LENS), [0.0, 0.0, 1.0, 1.0], half, 1.0);
        let cell = LENS / CELLS as f32;
        ui.d.ring(cx - cell / 2.0 - 1.0, cy - cell / 2.0 - 1.0, cell + 2.0, cell + 2.0, BLACK, 0.7, 2.5, 3.0);
        ui.d.ring(cx - cell / 2.0 - 1.0, cy - cell / 2.0 - 1.0, cell + 2.0, cell + 2.0, WHITE, 1.0, 2.5, 1.5);
        let s = c.map_or("Transparent".into(), |c| c.to_string());
        let w = ui.d.text.width(&s, 12.0, 600) + 20.0;
        ui.d.b(cx - w / 2.0, cy + half - 20.0, w, 24.0, BLACK, 0.78, 12.0);
        ui.d.num(&s, cx, cy + half - 8.0, 12.0, 600, WHITE, 1.0, 0.5);
    }

    fn library_page(&mut self, ui: &mut Ui, p: &mut Pen) {
        let th = ui.th;
        let q = self.words(0, Key::ColorFind);
        let (found, near) = color::search(&q);
        let only = self.set.color.family;
        let all = only >= ALL;
        let browsing = near.is_none() && q.trim().is_empty();
        let list: Vec<&color::Name> = if near.is_some() || all { found } else { found.into_iter().filter(|n| n.family == only as usize).collect() };
        let r = p.row(40.0);
        self.input_at(ui, rect(r.x, r.y, (r.w * 0.5).max(280.0), 40.0), 0, Key::ColorFind, "Search by name or code", "");
        let n = list.len();
        let s = match near {
            Some(c) => format!("The {n} names closest to {c}"),
            None => format!("{} {}{}", if n >= 1000 { format!("{},{:03}", n / 1000, n % 1000) } else { n.to_string() }, if all { String::new() } else { color::FAMILIES[only as usize].0.to_lowercase() + " " }, if n == 1 { "name" } else { "names" }),
        };
        ui.d.text_at(&s, r.right(), r.y + 20.0, 13.0, 500, th.ink, INK2, 1.0);
        if near.is_none() {
            let (mut x, mut r) = (p.x, p.row(32.0));
            for i in 0..=ALL {
                let i = if i == 0 { ALL } else { i - 1 };
                let (name, c) = color::FAMILIES.get(i as usize).copied().unwrap_or(("All", Hex::WHITE));
                let w = ui.d.text.width(name, 12.5, 600) + if i == ALL { 28.0 } else { 44.0 };
                if x + w > r.right() {
                    p.near(8.0);
                    (x, r) = (p.x, p.row(32.0));
                }
                let b = rect(x, r.y, w, 32.0);
                let act = Act::Pick(0, Key::ColorFamily, i);
                chip(ui, b, None, "", act, "", i == only || all && i == ALL);
                let ink = if i == only || all && i == ALL { th.on } else { th.ink };
                if i != ALL {
                    ui.d.dot(x + 18.0, r.y + 16.0, 15.0, rgb(c), 1.0);
                    ui.d.ring(x + 10.5, r.y + 8.5, 15.0, 15.0, WHITE, 0.5, 7.5, 1.0);
                }
                ui.d.text(name, x + if i == ALL { 14.0 } else { 31.0 }, r.y + 16.0, 12.5, 600, ink, 1.0);
                x += w + 7.0;
            }
        }
        if n == 0 {
            let s = if all { String::new() } else { format!(" in {}", color::FAMILIES[only as usize].0) };
            small(ui, p, &format!("No name matches “{}”{s}. Try a shorter word, or a code like #70E6D2.", q.trim()));
        } else if browsing {
            for (f, groups) in color::walls().iter().enumerate().filter(|(f, _)| all || *f == only as usize) {
                let r = p.row(28.0);
                let w = ui.d.text(color::FAMILIES[f].0, r.x, r.y + 14.0, 19.0, 700, th.ink, 1.0);
                ui.d.text(&groups.iter().map(|g| g.1.len()).sum::<usize>().to_string(), r.x + w + 8.0, r.y + 15.0, 13.0, 500, th.ink, INK2);
                for (t, names) in groups {
                    p.near(12.0);
                    let r = p.row(18.0);
                    let w = ui.d.text(color::TONES[*t], r.x, r.y + 9.0, 13.0, 600, th.ink, 1.0);
                    ui.d.text(&names.len().to_string(), r.x + w + 7.0, r.y + 9.0, 12.0, 400, th.ink, INK2);
                    p.near(6.0);
                    self.tiles(ui, p, names);
                }
            }
        } else {
            self.tiles(ui, p, &list);
        }
        small(ui, p, "Names come from CSS, the xkcd color survey, and color-names by David Aerne (MIT license).");
    }
    /// Colors edge to edge, each with its name on it. Only those that can be seen are drawn.
    fn tiles(&mut self, ui: &mut Ui, p: &mut Pen, names: &[&'static color::Name]) {
        let cols = ((p.w / 124.0) as usize).max(1);
        let (w, h) = (p.w / cols as f32, 58.0);
        let r = p.row(names.len().div_ceil(cols) as f32 * h);
        for (i, n) in names.iter().enumerate() {
            let b = rect(r.x + (i % cols) as f32 * w, r.y + (i / cols) as f32 * h, w, h);
            if b.bottom() < 0.0 || b.y > self.h {
                continue;
            }
            let act = Act::Do(Op::Color(ColorOp::Copy(n.hex.num())));
            let (hv, k) = ui.feel(act);
            let t = rect(b.x + 1.5, b.y + 1.5, b.w - 3.0, b.h - 3.0).grow(hv * 1.5 - (1.0 - k) * 8.0);
            let ink = on(n.hex);
            ui.d.fill(t, rgb(n.hex), 1.0, 9.0);
            ui.d.ring(t.x, t.y, t.w, t.h, ui.th.ink, 0.1 + 0.3 * hv, 9.0, 1.0);
            ui.d.fit(n.name, b.x + 11.0, b.y + 21.0, b.w - 20.0, 12.0, 600, ink, 1.0);
            ui.d.num(&n.hex.to_string(), b.x + 11.0, b.y + 39.0, 11.0, 400, ink, 0.85, 0.0);
            ui.zone(b, act, "");
        }
    }

    fn export_groups(&self) -> Vec<color::Group> {
        match self.set.color.from {
            0 => color::color_groups(self.color_at(0)),
            1 => color::pair_groups(self.color_at(1), self.color_at(2)),
            _ => color::image_groups(self.color_at(0), &self.pad.photo.iter().flat_map(|p| p.0.palette.iter().map(|s| s.hex)).collect::<Vec<_>>()),
        }
    }
    /// The bit of `skip` that belongs to a group of what is exported now.
    pub fn export_bit(&self, i: u8) -> u16 {
        1 << (self.set.color.from.min(2) * 5 + i.min(4))
    }
    fn export_text(&self) -> String {
        let g = self.export_groups();
        let on: Vec<&color::Group> = g.iter().enumerate().filter(|(i, _)| self.set.color.skip & self.export_bit(*i as u8) == 0).map(|g| g.1).collect();
        if on.is_empty() { String::new() } else { color::write(&on, self.set.color.kind as usize) }
    }
    fn export_page(&mut self, ui: &mut Ui, p: &mut Pen) {
        let side = 318.0;
        let mut q = Pen::new(p.x, p.row(0.0).y, p.w - side - 20.0, 20.0);
        let mut s = Pen::new(p.x + p.w - side, q.y, side, 20.0);
        let text = self.export_text();
        self.card(ui, &mut q, 22.0, 12.0, |_, ui, p| {
            let th = ui.th;
            if text.is_empty() {
                return small(ui, p, "Choose at least one group to export.");
            }
            for (i, l) in text.lines().enumerate() {
                if i > 0 {
                    p.near(0.0);
                }
                let r = p.row(21.0);
                // spaces at the beginning keep their width
                let tab = l.len() - l.trim_start().len();
                let (head, code) = l.trim_start().split_once('#').unwrap_or((l.trim_start(), ""));
                let mut x = r.x + tab as f32 * 9.0;
                x += ui.d.text(head, x, r.y + 10.5, 13.0, 400, th.ink, 1.0);
                if let Some(c) = code.get(..6).and_then(color::parse) {
                    ui.d.dot(x + 9.0, r.y + 10.5, 12.0, rgb(c), 1.0);
                    ui.d.ring(x + 3.0, r.y + 4.5, 12.0, 12.0, th.ink, 0.25, 6.0, 1.0);
                    ui.d.text(&format!("#{code}"), x + 20.0, r.y + 10.5, 13.0, 500, th.ink, 1.0);
                }
            }
        });
        self.card(ui, &mut s, 22.0, 14.0, |a, ui, p| {
            title(ui, p, "What to export");
            a.segment_row(ui, p, "", 0, Key::ColorFrom, &[(0, "Color"), (1, "Contrast"), (2, "Image")]);
            line(ui, p);
            title(ui, p, "Format");
            a.segment_row(ui, p, "", 0, Key::ColorKind, &[(0, "CSS"), (1, "Tailwind"), (2, "JSON")]);
            line(ui, p);
            title(ui, p, "Include");
            for (i, g) in a.export_groups().iter().enumerate() {
                a.toggle(ui, p, i as u8, Key::ColorGroup, g.label);
            }
            if a.set.color.from == 2 && a.pad.photo.is_none() {
                small(ui, p, "Open a picture in Image to get its palette too.");
            }
            let r = p.row(38.0);
            main_button(ui, r, Icon::Paste, "Copy code", if text.is_empty() { Act::Wall } else { Act::Do(Op::Color(ColorOp::CopyExport)) }, !text.is_empty(), "");
        });
        p.y = q.y.max(s.y);
    }
}

fn gfx_look() -> Look {
    Look { sh: 0.8, ..Default::default() }
}
/// Colors side by side with their codes under them: a color is used by a press, and a code is copied.
fn strip(ui: &mut Ui, r: Rect, colors: &[Hex], main: Hex, h: f32) {
    let th = ui.th;
    let dpr = ui.d.text.dpr;
    let n = colors.len();
    let at = |i: usize| ((r.x + r.w * i as f32 / n as f32) * dpr).round() / dpr;
    let gap = 3.0;
    for (i, c) in colors.iter().enumerate() {
        let b = rect(at(i), r.y, at(i + 1) - at(i) - if i + 1 < n { gap } else { 0.0 }, h);
        let act = Act::Do(Op::Color(ColorOp::Take(0, c.num())));
        let (hv, k) = ui.feel(act);
        ui.d.fill(b.grow((k - 1.0) * 10.0), rgb(*c), 1.0, 9.0);
        ui.d.ring(b.x, b.y, b.w, b.h, th.ink, mix(0.1, 0.5, hv), 9.0, 1.0);
        let (cx, cy) = b.mid();
        if *c == main {
            ui.d.ring(cx - 8.0, cy - 8.0, 16.0, 16.0, on(*c), 1.0, 8.0, 2.0);
        } else {
            ui.zone(b, act, "Use this color");
        }
        let s = &c.to_string()[1..];
        let size = if b.w < 48.0 { 10.0 } else { 11.5 };
        let code = rect(b.x, b.bottom() + 1.0, b.w, 22.0);
        let act = Act::Do(Op::Color(ColorOp::Copy(c.num())));
        // the same color twice would share one place to press
        let (hv, _) = ui.feel(act);
        ui.d.fill(code, th.ink, th.f1 * hv, 8.0);
        ui.d.num(s, cx, code.y + 11.0, size, 500, th.ink, mix(0.75, 1.0, hv), 0.5);
        ui.zone(code, act, "Copy code");
    }
}
/// A pale wheel with a dot for each color, and the shape between them that tells one harmony from another.
fn small_wheel(ui: &mut Ui, r: Rect, t: Tex, hue: f32, dots: &[(f32, f32, Hex)], slice: bool) {
    let th = ui.th;
    ui.d.photo(t.id, r, [0.0, 0.0, 1.0, 1.0], 0.0, 1.0);
    let (cx, cy) = r.mid();
    let far = r.w * 0.44;
    let at = |turn: f32, k: f32| { let a = (hue + turn).to_radians(); (cx + far * k * a.cos(), cy - far * k * a.sin()) };
    let n = dots.len();
    let spots: Vec<(f32, f32)> = dots.iter().map(|d| at(d.0, d.1)).collect();
    for i in 0..n {
        let (mut a, b) = (spots[i], spots[(i + 1) % n]);
        if slice {
            // to the middle, because neighbors cut a slice out of the wheel
            if i == 1 {
                continue;
            }
            a = (cx, cy);
            let b = spots[i];
            ui.d.line(a.0, a.1, b.0, b.1, 1.6, th.ink, 0.55);
            continue;
        }
        if n > 1 && (n > 2 || i == 0) {
            ui.d.line(a.0, a.1, b.0, b.1, 1.6, th.ink, 0.55);
        }
    }
    for ((turn, k, c), (x, y)) in dots.iter().zip(&spots).rev() {
        let size = if *turn == 0.0 && *k == 1.0 { 15.0 } else if *k < 1.0 { 8.5 } else { 11.0 };
        ui.d.soft(x - size / 2.0, y - size / 2.0 + 1.0, size, size, BLACK, 0.35, size / 2.0, 2.5);
        ui.d.dot(*x, *y, size, WHITE, 1.0);
        ui.d.dot(*x, *y, size - 3.0, rgb(*c), 1.0);
    }
}
