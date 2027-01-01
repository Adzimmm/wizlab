//! What pages are made of: cards of glass, lines with a choice, sliders, switches, buttons and places for files.

use crate::app::*;
use crate::gfx::*;
use crate::ui::*;

/// Where the next thing on a page goes.
pub struct Pen {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    /// the space between two things
    pub sp: f32,
    near: Option<f32>,
    fresh: bool,
}
impl Pen {
    pub fn new(x: f32, y: f32, w: f32, sp: f32) -> Pen {
        Pen { x, y, w, sp, near: None, fresh: true }
    }
    pub fn row(&mut self, h: f32) -> Rect {
        let near = self.near.take();
        if !self.fresh {
            self.y += near.unwrap_or(self.sp);
        }
        self.fresh = false;
        let r = rect(self.x, self.y, self.w, h);
        self.y += h;
        r
    }
    /// Another space before the next thing only.
    pub fn near(&mut self, v: f32) {
        self.near = Some(v);
    }
    /// Too narrow for a name and its choice beside each other at ease.
    pub fn slim(&self) -> bool {
        self.w < 420.0
    }
}

/// Two columns, the second `side` wide; where that is too narrow, one under the other.
pub fn sides(p: &mut Pen, side: f32) -> (Pen, Pen) {
    let y = p.row(0.0).y;
    if p.w < 640.0 {
        return (Pen::new(p.x, y, p.w, 20.0), Pen::new(p.x, y, p.w, 20.0));
    }
    (Pen::new(p.x, y, p.w - side - 20.0, 20.0), Pen::new(p.x + p.w - side, y, side, 20.0))
}
/// The second column begins under the first, if there is no room beside it.
pub fn under(s: &mut Pen, q: &Pen) {
    if s.x == q.x {
        *s = Pen::new(q.x, q.y + 20.0, q.w, 20.0);
    }
}

pub type Names<'a> = &'a [(usize, &'a str)];

/* ───────── without anything to choose ───────── */

/// A card of glass.
pub fn pane(ui: &mut Ui, r: Rect, round: f32) {
    let th = ui.th;
    if r.y < ui.d.h && r.bottom() > 0.0 && r.h > 1.0 {
        ui.d.glass(&[Melt { r, round, frost: 1.0, tint: th.card }], CARD, &th, Look::default());
    }
}
/// The coloured tile with the icon of a tool.
pub fn tile(ui: &mut Ui, x: f32, y: f32, size: f32, icon: Icon, colours: usize) {
    let (a, b) = TILES[colours % TILES.len()];
    let round = size * 0.278;
    ui.d.soft(x, y + size * 0.06, size, size, b, 0.3, round, size * 0.15);
    ui.d.grad(rect(x, y, size, size), a, b, 1.0, round);
    ui.d.ring(x, y, size, size, WHITE, 0.35, round, 1.0);
    ui.d.icon(icon, x + size / 2.0, y + size / 2.0, size * 0.52, WHITE, 1.0);
}
/// A circle with a tick in it, or an empty one.
pub fn tick(ui: &mut Ui, x: f32, y: f32, size: f32, on: bool, c: Rgb) {
    let th = ui.th;
    if on {
        ui.d.dot(x, y, size, c, 1.0);
        ui.d.icon(Icon::Check, x, y, size * 0.68, if th.dark > 0.5 { [0.06, 0.08, 0.1] } else { WHITE }, 1.0);
    } else {
        ui.d.ring(x - size / 2.0, y - size / 2.0, size, size, th.ink, 0.32, size / 2.0, 1.4);
    }
}
/// Like `fit`, but the letters get smaller before any are left out.
pub fn squeeze(ui: &mut Ui, s: &str, x: f32, y: f32, max: f32, size: f32, wt: u16) {
    let size = (size * max / ui.d.text.width(s, size, wt).max(1.0)).clamp(size * 0.78, size);
    ui.d.fit(s, x, y, max + 1.0, size, wt, ui.th.ink, 1.0);
}
pub fn title(ui: &mut Ui, p: &mut Pen, s: &str) {
    let r = p.row(18.0);
    ui.d.fit(s, r.x, r.y + 9.0, r.w, 14.0, 600, ui.th.ink, 1.0);
}
/// A few words in small letters, over as many lines as it takes.
pub fn small(ui: &mut Ui, p: &mut Pen, s: &str) {
    // on a phone everything is held farther from the eye than its size suggests
    let (size, line) = if p.w < 400.0 { (12.5, 18.0) } else { (11.5, 16.0) };
    let lines = ui.wrap(s, p.w, size, 400);
    let r = p.row(lines.len() as f32 * line);
    for (i, l) in lines.iter().enumerate() {
        ui.d.text(l, r.x, r.y + line / 2.0 + i as f32 * line, size, 400, ui.th.ink, INK2);
    }
}
/// The same with an icon before it.
pub fn signed(ui: &mut Ui, p: &mut Pen, icon: Icon, s: &str) {
    let lines = if p.slim() { ui.wrap(s, p.w - 20.0, 11.5, 400) } else { vec![s.to_string()] };
    let r = p.row(18.0 * lines.len().max(1) as f32);
    ui.d.icon(icon, r.x + 7.0, r.y + 9.0, 15.0, ui.th.ink, INK2);
    for (i, l) in lines.iter().enumerate() {
        ui.d.fit(l, r.x + 20.0, r.y + 9.0 + 18.0 * i as f32, r.w - 20.0, 11.5, 400, ui.th.ink, INK2);
    }
}
pub fn line(ui: &mut Ui, p: &mut Pen) {
    let r = p.row(1.0);
    ui.d.fill(r, ui.th.ink, 0.1, 0.0);
}
/// Ready, processing or completed.
pub fn badge(ui: &mut Ui, x: f32, y: f32, s: &str, busy: bool, done: bool, turn: f64) {
    let th = ui.th;
    let c = if busy { th.busy } else if done { th.good } else { th.ink };
    let w = ui.d.text.width(s, 11.5, 600) + 35.0;
    ui.d.b(x, y, w, 26.0, c, if busy || done { 0.14 } else { 0.08 }, 13.0);
    if busy {
        let a = (turn * 1.1 % 1.0) as f32 * std::f32::consts::TAU;
        ui.d.arc(x + 15.0, y + 13.0, 5.2, 1.8, c, 1.0, a, a + 4.2);
    } else if done {
        ui.d.icon(Icon::Check, x + 15.0, y + 13.0, 13.0, c, 1.0);
    } else {
        ui.d.dot(x + 15.0, y + 13.0, 7.0, c, 0.5);
    }
    ui.d.text(s, x + 25.0, y + 13.0, 11.5, 600, c, if busy || done { 1.0 } else { INK2 });
}
/// Numbered steps, with the ones that are done ticked off.
pub fn steps(ui: &mut Ui, p: &mut Pen, now: usize, names: [&str; 3]) {
    let th = ui.th;
    let r = p.row(24.0);
    let mut x = r.x;
    for (i, s) in names.iter().enumerate() {
        if i > 0 {
            let w = if p.w < 480.0 { 12.0 } else { 32.0 };
            ui.d.b(x, r.y + 11.5, w, 1.0, th.ink, 0.14, 0.0);
            x += w + 14.0;
        }
        let on = i <= now;
        let (c, a) = if on { (th.accent, 1.0) } else { (th.ink, INK2) };
        ui.d.dot(x + 12.0, r.y + 12.0, 24.0, c, if on { 0.16 } else { 0.07 });
        if i < now {
            ui.d.icon(Icon::Check, x + 12.0, r.y + 12.0, 13.0, c, 1.0);
        } else {
            ui.d.num(&(i + 1).to_string(), x + 12.0, r.y + 12.0, 10.5, 700, c, a, 0.5);
        }
        if p.w < 480.0 && i != now {
            x += 38.0; // only the step that is next has its name
            continue;
        }
        x += 32.0 + ui.d.text(s, x + 32.0, r.y + 12.0, 11.5, if i == now { 600 } else { 400 }, th.ink, if i == now { 1.0 } else { INK2 }) + 14.0;
    }
}
pub fn bar(ui: &mut Ui, r: Rect, v: f32, c: Rgb, turn: f64) {
    let th = ui.th;
    ui.d.fill(r, th.ink, 0.12, r.h / 2.0);
    if v >= 0.0 {
        ui.d.fill(rect(r.x, r.y, (r.w * v.min(1.0)).max(r.h), r.h), c, 1.0, r.h / 2.0);
    } else {
        // nobody knows how long it takes
        let t = (turn * 0.7 % 1.0) as f32;
        let w = r.w * 0.28;
        ui.d.clip(r, 0.0, 0.0);
        ui.d.b(r.x - w + (r.w + w) * t, r.y, w, r.h, c, 1.0, r.h / 2.0);
        ui.d.unclip();
    }
}

/* ───────── buttons ───────── */

pub fn soft_w(ui: &mut Ui, icon: bool, s: &str) -> f32 {
    ui.d.text.width(s, 12.5, 600) + if icon { 44.0 } else { 28.0 }
}
/// A quiet button: a capsule with words, and an icon if there is one.
#[allow(clippy::too_many_arguments)]
pub fn soft(ui: &mut Ui, x: f32, cy: f32, w: f32, icon: Option<Icon>, s: &str, act: Act, tip: &'static str) {
    chip(ui, rect(x, cy - 15.0, w, 30.0), icon, s, act, tip, false);
}
/// The same, and it can be switched on.
#[allow(clippy::too_many_arguments)]
pub fn chip(ui: &mut Ui, r: Rect, icon: Option<Icon>, s: &str, act: Act, tip: &'static str, on: bool) {
    let th = ui.th;
    let (hv, k) = ui.feel(act);
    let k = mix(1.0, k, 0.4);
    let (cx, cy) = r.mid();
    let b = rect(cx - r.w * k / 2.0, cy - r.h * k / 2.0, r.w * k, r.h * k);
    let (bg, ink, a) = if on { (th.accent, th.on, mix(0.94, 1.0, hv)) } else { (th.ink, th.ink, mix(th.f1, th.f2, hv)) };
    ui.d.fill(b, bg, a, r.h / 2.0);
    ui.d.ring(b.x, b.y, b.w, b.h, WHITE, mix(0.3, 0.1, th.dark), r.h / 2.0, 1.0);
    let left = if let Some(i) = icon { ui.d.icon_k(i, r.x + 18.0, cy, 15.0, k, ink, 0.95); 29.0 } else { 14.0 };
    ui.d.fit(s, r.x + left, cy, r.w - left - 8.0, 12.5, 600, ink, 1.0);
    ui.zone(r, act, tip);
}
/// From the right edge: the button, and where the next one to its left ends.
pub fn soft_right(ui: &mut Ui, right: f32, cy: f32, icon: Option<Icon>, s: &str, act: Act, tip: &'static str) -> f32 {
    let w = soft_w(ui, icon.is_some(), s);
    soft(ui, right - w, cy, w, icon, s, act, tip);
    right - w - 8.0
}
/// The button that does the work, in the colour the person chose.
pub fn main_button(ui: &mut Ui, r: Rect, icon: Icon, s: &str, act: Act, ready: bool, tip: &'static str) {
    let th = ui.th;
    let (hv, k) = ui.feel(act);
    let k = mix(1.0, k, 0.35);
    let (cx, cy) = r.mid();
    let b = rect(cx - r.w * k / 2.0, cy - r.h * k / 2.0, r.w * k, r.h * k);
    let (bg, ink, a) = if ready { (blend(th.accent, WHITE, 0.1 * hv), th.on, 1.0) } else { (th.ink, th.ink, 0.1) };
    if ready {
        ui.d.soft(b.x, b.y + 3.0, b.w, b.h, th.accent, 0.3, b.h / 2.0, 9.0);
    }
    ui.d.fill(b, bg, a, b.h / 2.0);
    if ready {
        ui.d.ring(b.x, b.y, b.w, b.h, WHITE, 0.28, b.h / 2.0, 1.0);
    }
    let tw = ui.d.text.width(s, 13.0, 600);
    let x = cx - (tw + 23.0) / 2.0;
    let ia = if ready { 1.0 } else { 0.5 };
    ui.d.icon_k(icon, x + 8.0, cy, 16.0, k, ink, ia);
    ui.d.text(s, x + 23.0, cy, 13.0, 600, ink, ia);
    ui.zone(r, act, tip);
}
pub fn main_w(ui: &mut Ui, s: &str) -> f32 {
    ui.d.text.width(s, 13.0, 600) + 59.0
}
/// Only an icon.
pub fn icon_button(ui: &mut Ui, cx: f32, cy: f32, icon: Icon, size: f32, act: Act, a: f32, tip: &'static str) {
    ui.button(rect(cx - 15.0, cy - 15.0, 30.0, 30.0), icon, size, act, false, a, tip);
}

/* ───────── what remembers a choice ───────── */

impl App {
    /// A card of glass around what `f` draws; it is as high as that turns out to be.
    pub fn card(&mut self, ui: &mut Ui, p: &mut Pen, pad: f32, sp: f32, f: impl FnOnce(&mut App, &mut Ui, &mut Pen)) {
        let i = self.card_no;
        self.card_no += 1;
        if self.cards.len() <= i {
            self.cards.push(1.0);
        }
        let r = p.row(self.cards[i]);
        pane(ui, r, 18.0);
        let mut q = Pen::new(r.x + pad, r.y + pad, r.w - 2.0 * pad, sp);
        f(self, ui, &mut q);
        let h = q.y - r.y + pad;
        if (h - self.cards[i]).abs() > 0.5 {
            self.cards[i] = h;
            self.relay = true;
        }
        p.y = r.y + h;
    }

    /// The button that opens a list, with its right end at `right`. Returns where it begins.
    #[allow(clippy::too_many_arguments)]
    pub fn popup(&mut self, ui: &mut Ui, right: f32, cy: f32, max: f32, st: u8, k: Key, names: Names) -> f32 {
        let th = ui.th;
        let on = self.pick_of(st, k);
        let now = names.iter().find(|n| n.0 == on).map_or("Custom", |n| n.1);
        let w = (ui.d.text.width(now, 12.5, 500) + 44.0).clamp(84.0, max.max(84.0));
        let r = rect(right - w, cy - 15.0, w, 30.0);
        let act = Act::Menu(st, k);
        let (hv, _) = ui.feel(act);
        let open = self.menu == Some((st, k));
        ui.d.fill(r, th.ink, mix(th.f1, th.f2, if open { 1.0 } else { hv }), 15.0);
        ui.d.ring(r.x, r.y, r.w, r.h, if open { th.accent } else { WHITE }, if open { 0.9 } else { mix(0.3, 0.1, th.dark) }, 15.0, if open { 1.5 } else { 1.0 });
        ui.d.fit(now, r.x + 14.0, cy, w - 40.0, 12.5, 500, th.ink, 1.0);
        ui.d.icon(Icon::UpDown, r.right() - 16.0, cy, 15.0, th.ink, INK2);
        ui.zone(r, act, "");
        if open {
            self.menu_at = Some(Menu { at: r, names: names.iter().map(|n| (n.0, n.1.to_string())).collect() });
        }
        r.x
    }
    /// A name at the left, a list to choose from at the right.
    pub fn pick_row(&mut self, ui: &mut Ui, p: &mut Pen, name: &str, st: u8, k: Key, names: Names) {
        let r = p.row(30.0);
        let x = self.popup(ui, r.right(), r.y + 15.0, r.w * 0.62, st, k, names);
        ui.d.fit(name, r.x, r.y + 15.0, x - r.x - 10.0, 13.0, 400, ui.th.ink, 1.0);
    }
    /// The same, where another number can be typed too.
    #[allow(clippy::too_many_arguments)]
    pub fn pick_or_type(&mut self, ui: &mut Ui, p: &mut Pen, name: &str, st: u8, k: Key, names: Names, typed: Key, hint: &str, unit: &str) {
        // where the three have no room beside each other, the name goes over the other two
        let over = p.w < 310.0;
        if over {
            let r = p.row(18.0);
            ui.d.text(name, r.x, r.y + 9.0, 13.0, 400, ui.th.ink, 1.0);
            p.near(8.0);
        }
        let r = p.row(30.0);
        let x = self.popup(ui, r.right(), r.y + 15.0, r.w * if over { 0.55 } else { 0.4 }, st, k, names);
        let w = if over { x - r.x - 8.0 } else if p.slim() { 74.0 } else { 104.0 };
        self.input_at(ui, rect(x - w - 8.0, r.y, w, 30.0), st, typed, hint, unit);
        if !over {
            ui.d.fit(name, r.x, r.y + 15.0, x - w - r.x - 18.0, 13.0, 400, ui.th.ink, 1.0);
        }
    }
    /// One of a few, side by side on one track. Returns false when they do not fit.
    pub fn segments(&mut self, ui: &mut Ui, r: Rect, st: u8, k: Key, names: Names) {
        let th = ui.th;
        let on = self.pick_of(st, k);
        let each = (r.w - 4.0) / names.len() as f32;
        ui.d.fill(r, th.ink, th.f1, r.h / 2.0);
        if let Some(i) = names.iter().position(|n| n.0 == on) {
            let s = self.segs.entry((st, k)).or_insert(Spring::new(i as f32, 320.0, 0.8));
            s.to = i as f32;
            let x = r.x + 2.0 + s.v * each;
            ui.d.soft(x, r.y + 3.0, each, r.h - 4.0, BLACK, 0.16, r.h / 2.0 - 2.0, 4.0);
            ui.d.b(x, r.y + 2.0, each, r.h - 4.0, if th.dark > 0.5 { blend(th.bg, WHITE, 0.3) } else { WHITE }, 1.0, r.h / 2.0 - 2.0);
        }
        for (i, n) in names.iter().enumerate() {
            let act = Act::Pick(st, k, n.0 as u8);
            let (hv, _) = ui.feel(act);
            let b = rect(r.x + 2.0 + i as f32 * each, r.y, each, r.h);
            let s = ui.d.short(n.1, each - 8.0, 12.0, 600).into_owned();
            ui.d.text_at(&s, b.x + each / 2.0, r.y + r.h / 2.0, 12.0, 600, th.ink, if n.0 == on { 1.0 } else { mix(INK2, 1.0, hv) }, 0.5);
            ui.zone(b, act, "");
        }
    }
    pub fn segment_row(&mut self, ui: &mut Ui, p: &mut Pen, name: &str, st: u8, k: Key, names: Names) {
        let need: f32 = names.iter().map(|n| ui.d.text.width(n.1, 12.0, 600) + 26.0).fold(0.0, f32::max) * names.len() as f32 + 4.0;
        if name.is_empty() {
            let r = p.row(30.0);
            self.segments(ui, r, st, k, names);
        } else if p.slim() {
            let r = p.row(16.0);
            ui.d.text(name, r.x, r.y + 8.0, 13.0, 400, ui.th.ink, 1.0);
            p.near(8.0);
            let r = p.row(30.0);
            self.segments(ui, r, st, k, names);
        } else {
            let r = p.row(30.0);
            ui.d.text(name, r.x, r.y + 15.0, 13.0, 400, ui.th.ink, 1.0);
            let w = need.min(r.w * 0.66);
            self.segments(ui, rect(r.right() - w, r.y, w, 30.0), st, k, names);
        }
    }
    pub fn slider(&mut self, ui: &mut Ui, p: &mut Pen, st: u8, k: Key, name: &str, value: &str) {
        let th = ui.th;
        let v = self.level(st, k).clamp(0.0, 1.0);
        let (slim, act) = (p.slim(), Act::Slide(st, k));
        let t = if slim {
            if !name.is_empty() {
                let r = p.row(16.0);
                ui.d.text(name, r.x, r.y + 8.0, 13.0, 400, th.ink, 1.0);
                ui.d.num(value, r.right(), r.y + 8.0, 12.5, 600, th.ink, 1.0, 1.0);
                p.near(2.0);
            }
            p.row(24.0)
        } else {
            let r = p.row(30.0);
            ui.d.text(name, r.x, r.y + 15.0, 13.0, 400, th.ink, 1.0);
            ui.d.num(value, r.right(), r.y + 15.0, 12.5, 600, th.ink, 1.0, 1.0);
            let left = (ui.d.text.width(name, 13.0, 400) + 18.0).max(r.w * 0.22);
            rect(r.x + left, r.y + 3.0, r.w - left - 56.0, 24.0)
        };
        let (hv, kk) = ui.feel(act);
        let (y, x) = (t.y + 12.0, t.x + 10.0 + v * (t.w - 20.0));
        ui.d.b(t.x, y - 2.5, t.w, 5.0, th.ink, 0.14, 2.5);
        ui.d.b(t.x, y - 2.5, x - t.x, 5.0, th.accent, 1.0, 2.5);
        let (w, h) = (24.0 + hv * 2.0 + (1.0 - kk) * 10.0, 17.0 + hv + (1.0 - kk) * 6.0);
        ui.d.soft(x - w / 2.0, y - h / 2.0 + 1.5, w, h, BLACK, 0.34, h / 2.0, 5.0);
        ui.d.b(x - w / 2.0, y - h / 2.0, w, h, WHITE, 1.0, h / 2.0);
        ui.zone(t, act, "");
    }
    pub fn toggle(&mut self, ui: &mut Ui, p: &mut Pen, st: u8, k: Key, name: &str) {
        let th = ui.th;
        let on = self.flag(st, k);
        let r = p.row(26.0);
        let act = Act::Flip(st, k);
        let s = self.segs.entry((st, k)).or_insert(Spring::new(on as u8 as f32, 320.0, 0.8));
        s.to = on as u8 as f32;
        let v = s.v;
        let (hv, kk) = ui.feel(act);
        ui.d.fit(name, r.x, r.y + 13.0, r.w - 56.0, 13.0, 400, th.ink, 1.0);
        let t = rect(r.right() - 42.0, r.y + 1.0, 42.0, 24.0);
        ui.d.fill(t, th.ink, 0.16 + 0.06 * hv, 12.0);
        ui.d.fill(t, th.accent, v.clamp(0.0, 1.0), 12.0);
        let wide = 22.0 + (1.0 - kk) * 24.0;
        let x = mix(t.x + 2.0, t.right() - 2.0 - wide, v);
        ui.d.b(x, t.y + 2.0, wide, 20.0, WHITE, 1.0, 10.0);
        ui.zone(r, act, "");
    }
    /// A name, and a place to type at the right of it.
    #[allow(clippy::too_many_arguments)]
    pub fn entry(&mut self, ui: &mut Ui, p: &mut Pen, name: &str, st: u8, k: Key, hint: &str, unit: &str) {
        if p.slim() && !name.is_empty() {
            let r = p.row(16.0);
            ui.d.text(name, r.x, r.y + 8.0, 13.0, 400, ui.th.ink, 1.0);
            p.near(7.0);
            let r = p.row(32.0);
            return self.input_at(ui, r, st, k, hint, unit);
        }
        let r = p.row(32.0);
        let left = if name.is_empty() { 0.0 } else { ui.d.text(name, r.x, r.y + 16.0, 13.0, 400, ui.th.ink, 1.0); (r.w * 0.38).max(ui.d.text.width(name, 13.0, 400) + 16.0) };
        self.input_at(ui, rect(r.x + left, r.y, r.w - left, r.h), st, k, hint, unit);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn input_at(&mut self, ui: &mut Ui, r: Rect, st: u8, k: Key, hint: &str, unit: &str) {
        let th = ui.th;
        let on = self.typing == Some((st, k));
        let act = Act::Type(st, k);
        let (hv, _) = ui.feel(act);
        let round = (r.h / 2.0).min(12.0);
        ui.d.fill(r, if th.dark > 0.5 { BLACK } else { WHITE }, mix(0.5, 0.22, th.dark), round);
        ui.d.ring(r.x, r.y, r.w, r.h, if on { th.accent } else { th.ink }, if on { 1.0 } else { mix(0.14, 0.24, hv) }, round, if on { 1.6 } else { 1.0 });
        let uw = if unit.is_empty() { 0.0 } else { ui.d.text.width(unit, 11.5, 500) + 9.0 };
        if uw > 0.0 {
            ui.d.text(unit, r.right() - uw - 2.0, r.y + r.h / 2.0, 11.5, 500, th.ink, INK2);
        }
        let keep = matches!(k, Key::Find | Key::Hist | Key::Links | Key::ColorFind);
        let mut f = if on || keep { self.fields.remove(&(st, k)).unwrap_or_default() } else { let mut f = Field::with(&self.words(st, k)); f.go(0, false); f };
        // a password is shown while it is typed, and hidden afterwards
        if k == Key::QrPass && !on {
            f.text = "•".repeat(f.text.chars().count());
        }
        ui.field(&mut f, rect(r.x + 11.0, r.y, r.w - 20.0 - uw, r.h), 13.0, 400, on, hint, 1.0);
        if on || keep {
            self.fields.insert((st, k), f);
        }
        ui.zone(r, act, "");
    }
    /// A number with a smaller and a larger beside it.
    pub fn count(&mut self, ui: &mut Ui, p: &mut Pen, st: u8, k: Key, name: &str) {
        let th = ui.th;
        let r = p.row(30.0);
        ui.d.fit(name, r.x, r.y + 15.0, r.w - 138.0, 13.0, 400, th.ink, 1.0);
        for (i, up) in [(0.0, true), (1.0, false)] {
            let b = rect(r.right() - 30.0 * (i + 1.0), r.y, 30.0, 30.0);
            let act = Act::Bump(st, k, up);
            let (hv, kk) = ui.feel(act);
            let (cx, cy) = b.mid();
            ui.d.dot(cx, cy, 25.0 * kk, th.ink, mix(th.f1, th.f2, hv));
            ui.d.b(cx - 4.5, cy - 0.75, 9.0, 1.5, th.ink, 1.0, 0.7);
            if up {
                ui.d.b(cx - 0.75, cy - 4.5, 1.5, 9.0, th.ink, 1.0, 0.7);
            }
            ui.zone(b, act, "");
        }
        self.input_at(ui, rect(r.right() - 128.0, r.y, 62.0, 30.0), st, k, "", "");
    }

    /// Where files are dropped, or chosen after a click.
    pub fn drop_area(&mut self, ui: &mut Ui, p: &mut Pen, name: &str, detail: &str, icon: Icon, button: &str) {
        let th = ui.th;
        if self.phone() {
            let r = p.row(92.0);
            let act = Act::Do(Op::Add);
            let (_, k) = ui.feel(act);
            let (c, cy) = (th.accent, r.y + 46.0);
            ui.d.fill(r, c, 0.07, 18.0);
            ui.d.dashes(r, c, 0.42, 18.0, 1.2);
            ui.d.fill(rect(r.x + 16.0, cy - 27.0, 54.0, 54.0), c, 0.14, 15.0);
            ui.d.icon_k(icon, r.x + 43.0, cy, 27.0, k, c, 1.0);
            ui.d.fit(button, r.x + 86.0, cy - 10.0, r.w - 128.0, 15.0, 600, c, 1.0);
            ui.d.fit(detail, r.x + 86.0, cy + 12.0, r.w - 100.0, 12.0, 400, th.ink, INK2);
            return ui.zone(r, act, "");
        }
        let r = p.row(112.0);
        let act = Act::Do(Op::Add);
        let (hv, k) = ui.feel(act);
        let over = self.mo.drop.v.clamp(0.0, 1.0);
        let c = th.accent;
        ui.d.fill(r, c, mix(0.04, 0.12, over.max(hv * 0.4)), 18.0);
        ui.d.dashes(r, c, mix(0.42, 0.95, over.max(hv * 0.6)), 18.0, 1.2);
        let cy = r.y + 56.0;
        let b = rect(r.x + 22.0, cy - 29.0, 58.0, 58.0);
        ui.d.fill(b, c, 0.12, 16.0);
        ui.d.icon_k(icon, b.x + 29.0, cy, 29.0, k, c, 1.0);
        let w = ui.d.text.width(button, 12.5, 600) + 34.0;
        let q = rect(r.right() - 22.0 - w, cy - 17.0, w, 34.0);
        ui.d.fill(q, c, mix(0.14, 0.24, hv), 17.0);
        ui.d.text_at(button, q.x + w / 2.0, cy, 12.5, 600, c, 1.0, 0.5);
        let (x, max) = (b.right() + 18.0, q.x - b.right() - 30.0);
        ui.d.fit(if over > 0.5 { "Drop to add your files" } else { name }, x, cy - 10.0, max, 15.0, 600, th.ink, 1.0);
        ui.d.fit(detail, x, cy + 12.0, max, 12.0, 400, th.ink, INK2);
        ui.zone(r, act, "");
    }
    /// Where new files go, and the button to change that.
    pub fn save_to(&mut self, ui: &mut Ui, p: &mut Pen) {
        let th = ui.th;
        let n = if cfg!(target_os = "android") { "Download › WizLab".into() } else { self.set.folder.display().to_string() };
        let act = Act::Do(Op::Folder);
        if p.slim() {
            let r = p.row(18.0);
            ui.d.icon(Icon::Folder, r.x + 8.0, r.y + 9.0, 16.0, th.ink, 1.0);
            ui.d.text("Save to", r.x + 23.0, r.y + 9.0, 13.0, 600, th.ink, 1.0);
            p.near(8.0);
            let n = short_path(ui, &n, r.w - 4.0, 12.5);
            small(ui, p, &n);
            if cfg!(target_os = "android") {
                return; // the one folder that every app on a phone may show
            }
            p.near(10.0);
            let r = p.row(30.0);
            let w = soft_w(ui, false, "Change folder…");
            return soft(ui, r.x, r.y + 15.0, w, None, "Change folder…", act, "");
        }
        let r = p.row(36.0);
        let x = soft_right(ui, r.right(), r.y + 18.0, None, "Change…", act, "");
        ui.d.icon(Icon::Folder, r.x + 11.0, r.y + 18.0, 21.0, th.accent, 1.0);
        ui.d.text("Save to", r.x + 34.0, r.y + 9.0, 11.5, 400, th.ink, INK2);
        let n = short_path(ui, &n, x - r.x - 44.0, 13.0);
        ui.d.text(&n, r.x + 34.0, r.y + 27.0, 13.0, 500, th.ink, 1.0);
    }
}

/// A long path loses its middle, because its end says the most.
pub fn short_path(ui: &mut Ui, s: &str, max: f32, size: f32) -> String {
    if ui.d.text.width(s, size, 500) <= max {
        return s.into();
    }
    let c: Vec<char> = s.chars().collect();
    let mut keep = c.len();
    while keep > 6 {
        keep -= 1;
        let (a, b) = (keep * 2 / 5, keep - keep * 2 / 5);
        let t: String = c[..a].iter().collect::<String>() + "…" + &c[c.len() - b..].iter().collect::<String>();
        if ui.d.text.width(&t, size, 500) <= max {
            return t;
        }
    }
    String::new()
}
