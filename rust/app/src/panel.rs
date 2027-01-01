//! The glass on the right: what can be chosen for the open tool. The parts it is made of are used in Settings too.

use crate::app::*;
use crate::gfx::*;
use crate::ui::*;
use wizlab_engine::images::Format;
use wizlab_engine::recipe::*;
use wizlab_engine::{download, files};

/// Where the next control goes.
pub struct Pen {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    /// only what is inside can be seen and pressed
    pub inside: Rect,
}
impl Pen {
    fn row(&mut self, h: f32) -> Rect {
        let r = rect(self.x, self.y, self.w, h);
        self.y += h;
        r
    }
    pub fn gap(&mut self, h: f32) {
        self.y += h;
    }
}
/// Part of a zone that shows inside a scrolled box.
pub fn seen(ui: &mut Ui, r: Rect, inside: Rect, act: Act, tip: &'static str) {
    let c = r.cut(inside);
    if c.w > 2.0 && c.h > 2.0 {
        ui.zone(c, act, tip);
    }
}

impl App {
    /* ───────── parts ───────── */

    pub fn head(&mut self, ui: &mut Ui, p: &mut Pen, s: &str) {
        let r = p.row(26.0);
        ui.d.text(s, r.x + 2.0, r.y + 11.0, 12.0, 600, ui.th.ink, INK2);
    }
    pub fn note(&mut self, ui: &mut Ui, p: &mut Pen, s: &str) {
        for l in ui.wrap(s, p.w - 4.0, 12.0, 400) {
            let r = p.row(16.5);
            ui.d.text(&l, r.x + 2.0, r.y + 8.0, 12.0, 400, ui.th.ink, INK2);
        }
        p.gap(8.0);
    }
    /// One of several: side by side when there is room, and as many lines of pills as it takes when there is not.
    pub fn choice(&mut self, ui: &mut Ui, p: &mut Pen, st: u8, k: Key, names: &[(usize, &str)]) {
        let th = ui.th;
        let on = self.pick_of(st, k);
        let wide: Vec<f32> = names.iter().map(|n| ui.d.text.width(n.1, 12.5, 600)).collect();
        let most = wide.iter().cloned().fold(0.0, f32::max);
        if (most + 14.0) * names.len() as f32 <= p.w {
            let r = p.row(32.0);
            let each = (r.w - 4.0) / names.len() as f32;
            ui.d.fill(r, th.ink, th.f1, 16.0);
            if let Some(i) = names.iter().position(|n| n.0 == on) {
                let s = self.segs.entry((st, k)).or_insert(Spring::new(i as f32, 320.0, 0.8));
                s.to = i as f32;
                ui.d.b(r.x + 2.0 + s.v * each, r.y + 2.0, each, 28.0, th.ink, th.pill + 0.06, 14.0);
            }
            for (i, n) in names.iter().enumerate() {
                let act = Act::Pick(st, k, n.0 as u8);
                let (hv, _) = ui.feel(act);
                let b = rect(r.x + 2.0 + i as f32 * each, r.y, each, 32.0);
                ui.d.text_at(n.1, b.x + each / 2.0, r.y + 16.0, 12.5, 600, th.ink, if n.0 == on { 1.0 } else { mix(INK2, 1.0, hv) }, 0.5);
                seen(ui, b, p.inside, act, "");
            }
        } else {
            let (mut x, mut y) = (p.x, p.y);
            for (n, w) in names.iter().zip(wide) {
                let w = w + 22.0;
                if x + w > p.x + p.w + 0.5 && x > p.x {
                    (x, y) = (p.x, y + 34.0);
                }
                self.chip(ui, rect(x, y, w, 29.0), n.1, n.0 == on, Act::Pick(st, k, n.0 as u8), p.inside);
                x += w + 5.0;
            }
            p.y = y + 29.0;
        }
        p.gap(10.0);
    }
    pub fn chip(&mut self, ui: &mut Ui, r: Rect, s: &str, on: bool, act: Act, inside: Rect) {
        let th = ui.th;
        let (hv, k) = ui.feel(act);
        let (cx, cy) = r.mid();
        let k = mix(1.0, k, 0.5);
        let b = rect(cx - r.w * k / 2.0, cy - r.h * k / 2.0, r.w * k, r.h * k);
        if on {
            ui.d.fill(b, th.ink, 0.95, r.h / 2.0);
        } else {
            ui.d.fill(b, th.ink, mix(th.f1, th.f2, hv), r.h / 2.0);
        }
        ui.d.text_at(s, cx, cy, 12.5, 600, if on { th.bg } else { th.ink }, if on { 1.0 } else { 0.9 }, 0.5);
        seen(ui, r, inside, act, "");
    }
    pub fn slider(&mut self, ui: &mut Ui, p: &mut Pen, st: u8, k: Key, name: &str, value: &str) {
        let th = ui.th;
        let v = self.level(st, k).clamp(0.0, 1.0);
        let r = p.row(44.0);
        ui.d.text(name, r.x + 2.0, r.y + 9.0, 13.0, 500, th.ink, 1.0);
        ui.d.num(value, r.right() - 2.0, r.y + 9.0, 13.0, 600, th.ink, 1.0, 1.0);
        let act = Act::Slide(st, k);
        let (hv, kk) = ui.feel(act);
        let (y, x) = (r.y + 30.0, r.x + 10.0 + v * (r.w - 20.0));
        ui.d.b(r.x + 2.0, y - 2.5, r.w - 4.0, 5.0, th.ink, th.f2, 2.5);
        ui.d.b(r.x + 2.0, y - 2.5, x - r.x - 2.0, 5.0, self.tool.hue(), 1.0, 2.5);
        let s = 17.0 + hv * 1.5 + (1.0 - kk) * 12.0;
        ui.d.soft(x - s / 2.0, y - s / 2.0 + 1.5, s, s, BLACK, 0.34, s / 2.0, 5.0);
        ui.d.dot(x, y, s, WHITE, 1.0);
        seen(ui, rect(r.x, r.y + 18.0, r.w, 26.0), p.inside, act, "");
        p.gap(8.0);
    }
    pub fn toggle(&mut self, ui: &mut Ui, p: &mut Pen, st: u8, k: Key, name: &str) {
        let th = ui.th;
        let on = self.flag(st, k);
        let r = p.row(32.0);
        let act = Act::Flip(st, k);
        let s = self.segs.entry((st, k)).or_insert(Spring::new(on as u8 as f32, 320.0, 0.8));
        s.to = on as u8 as f32;
        let v = s.v;
        let (hv, kk) = ui.feel(act);
        ui.d.fit(name, r.x + 2.0, r.y + 16.0, r.w - 56.0, 13.0, 500, th.ink, 1.0);
        let t = rect(r.right() - 42.0, r.y + 4.0, 40.0, 24.0);
        ui.d.fill(t, th.ink, th.f2 + 0.06 * hv, 12.0);
        ui.d.fill(t, self.tool_or_green(), v.clamp(0.0, 1.0), 12.0);
        let wide = 20.0 + (1.0 - kk) * 24.0;
        let x = mix(t.x + 2.0, t.right() - 2.0 - wide, v);
        ui.d.b(x, t.y + 2.0, wide, 20.0, WHITE, 1.0, 10.0);
        seen(ui, r, p.inside, act, "");
        p.gap(4.0);
    }
    fn tool_or_green(&self) -> Rgb {
        if matches!(self.view, View::Tool(_)) { self.tool.hue() } else { Tool::Crop.hue() }
    }
    /// A line to type in, with a unit behind it.
    pub fn input(&mut self, ui: &mut Ui, p: &mut Pen, st: u8, k: Key, hint: &str, unit: &str) {
        let r = p.row(34.0);
        self.input_at(ui, r, st, k, hint, unit, p.inside);
        p.gap(8.0);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn input_at(&mut self, ui: &mut Ui, r: Rect, st: u8, k: Key, hint: &str, unit: &str, inside: Rect) {
        let th = ui.th;
        let on = self.typing == Some((st, k));
        let act = Act::Type(st, k);
        let (hv, _) = ui.feel(act);
        ui.d.fill(r, th.ink, if on { th.f2 } else { mix(th.f1, th.f2, hv * 0.5) }, 10.0);
        if on {
            ui.d.ring(r.x, r.y, r.w, r.h, self.tool_or_green(), 0.9, 10.0, 1.5);
        }
        let uw = if unit.is_empty() { 0.0 } else { ui.d.text.width(unit, 12.0, 500) + 10.0 };
        if uw > 0.0 {
            ui.d.text(unit, r.right() - uw - 2.0, r.y + r.h / 2.0, 12.0, 500, th.ink, INK2);
        }
        let mut f = if on { self.fields.remove(&(st, k)).unwrap_or_default() } else { let mut f = Field::with(&self.words(st, k)); f.go(0, false); f };
        // a password is shown while it is typed, and hidden afterwards
        if k == Key::QrPass && !on {
            f.text = "•".repeat(f.text.chars().count());
        }
        ui.field(&mut f, rect(r.x + 11.0, r.y, r.w - 20.0 - uw, r.h), 13.0, 500, on, hint, 1.0);
        if on {
            self.fields.insert((st, k), f);
        }
        seen(ui, r, inside, act, "");
    }
    /// A number with a smaller and a larger beside it.
    pub fn count(&mut self, ui: &mut Ui, p: &mut Pen, st: u8, k: Key, name: &str) {
        let th = ui.th;
        let r = p.row(34.0);
        ui.d.text(name, r.x + 2.0, r.y + 17.0, 13.0, 500, th.ink, 1.0);
        let b = |i: f32| rect(r.right() - 30.0 * (i + 1.0), r.y + 2.0, 30.0, 30.0);
        for (i, up, sign) in [(0.0, true, true), (1.0, false, false)] {
            let act = Act::Bump(st, k, up);
            let (hv, kk) = ui.feel(act);
            let (cx, cy) = b(i).mid();
            ui.d.dot(cx, cy, 26.0 * kk, th.ink, mix(th.f1, th.f2, hv));
            ui.d.b(cx - 4.5, cy - 0.8, 9.0, 1.7, th.ink, 1.0, 0.8);
            if sign {
                ui.d.b(cx - 0.8, cy - 4.5, 1.7, 9.0, th.ink, 1.0, 0.8);
            }
            seen(ui, b(i), p.inside, act, "");
        }
        self.input_at(ui, rect(r.right() - 132.0, r.y + 1.0, 66.0, 32.0), st, k, "", "", p.inside);
        p.gap(8.0);
    }
    /// A wide button.
    pub fn wide(&mut self, ui: &mut Ui, p: &mut Pen, icon: Icon, s: &str, op: Op) {
        let th = ui.th;
        let r = p.row(34.0);
        let act = Act::Do(op);
        let (hv, k) = ui.feel(act);
        ui.d.fill(r, th.ink, mix(th.f1, th.f2, hv), 12.0);
        ui.d.icon_k(icon, r.x + 19.0, r.y + 17.0, 17.0, k, th.ink, 0.95);
        ui.d.fit(s, r.x + 36.0, r.y + 17.0, r.w - 46.0, 13.0, 600, th.ink, 1.0);
        seen(ui, r, p.inside, act, "");
        p.gap(8.0);
    }
    /// A chosen file, and a way to let go of it.
    fn chosen(&mut self, ui: &mut Ui, p: &mut Pen, icon: Icon, name: &str, pick: Op, drop: Op) {
        let y = p.y;
        self.wide(ui, p, icon, name, pick);
        let c = rect(p.x + p.w - 32.0, y + 2.0, 30.0, 30.0);
        ui.button(c, Icon::Close, 13.0, Act::Do(drop), false, 0.8, "");
        ui.zones.pop();
        seen(ui, c, p.inside, Act::Do(drop), "Remove");
    }

    /* ───────── the panel ───────── */

    pub fn draw_panel(&mut self, ui: &mut Ui) {
        let View::Tool(tool) = self.view else { return };
        let th = ui.th;
        let r = self.g.panel;
        ui.zone(r, Act::Wall, "");
        let inside = rect(r.x + 4.0, r.y + 50.0, r.w - 8.0, r.h - 54.0);
        ui.zone(inside, Act::Panel, "");
        ui.d.icon(tool.about().2, r.x + 27.0, r.y + 27.0, 20.0, tool.hue(), 1.0);
        ui.d.fit(if tool == Tool::Recipes { "Recipe" } else { tool.name() }, r.x + 46.0, r.y + 27.0, r.w - 100.0, 15.0, 700, th.ink, 1.0);
        let on = self.set.stars.contains(&tool);
        ui.button(rect(r.right() - 46.0, r.y + 9.0, 36.0, 36.0), if on { Icon::Starred } else { Icon::Star }, 18.0, Act::Do(Op::Star(tool)), false, if on { 1.0 } else { 0.7 }, "Favourite");

        ui.d.clip(inside, 22.0, 8.0);
        let mut p = Pen { x: r.x + 18.0, y: inside.y + 8.0 - self.scroll[2], w: r.w - 36.0, inside };
        let top = p.y;
        match tool {
            Tool::Recipes => self.recipe_panel(ui, &mut p),
            Tool::Split => self.split_panel(ui, &mut p),
            Tool::Private => self.private_panel(ui, &mut p),
            Tool::Rename => {
                self.head(ui, &mut p, "New name");
                self.names(ui, &mut p);
                self.note(ui, &mut p, "Every file is copied under its new name, in the order shown. The originals keep theirs.");
            }
            Tool::Gif => self.gif_panel(ui, &mut p),
            Tool::Video => self.video_panel(ui, &mut p),
            Tool::Download => self.download_panel(ui, &mut p),
            Tool::Qr => self.qr_panel(ui, &mut p),
            _ => {
                if tool != Tool::Convert && tool != Tool::Compress {
                    self.step_panel(ui, &mut p, 0);
                }
                self.out_panel(ui, &mut p, tool);
            }
        }
        ui.d.unclip();
        let tall = p.y - top + 24.0;
        self.most[2] = (tall - inside.h).max(0.0);
        self.scroll[2] = self.scroll[2].clamp(0.0, self.most[2]);
    }

    fn step_panel(&mut self, ui: &mut Ui, p: &mut Pen, st: u8) {
        let Some(s) = self.rec().steps.get(st as usize).cloned() else { return };
        match s {
            Step::Resize(_) => {
                self.head(ui, p, "Longest edge");
                self.choice(ui, p, st, Key::Edge, &[(0, "Original"), (1, "3840"), (2, "2560"), (3, "1920"), (4, "1280"), (5, "800")]);
                self.input(ui, p, st, Key::EdgePx, "Another size", "px");
            }
            Step::Social { to, .. } => {
                self.head(ui, p, "For");
                self.places(ui, p, st, to);
                self.head(ui, p, "When the shape differs");
                self.choice(ui, p, st, Key::Fit, &[(0, "Fill"), (1, "White"), (2, "Blur")]);
            }
            Step::Crop { ratio, .. } => {
                self.head(ui, p, "Shape");
                let v: Vec<_> = RATIOS.iter().enumerate().map(|(i, r)| (i, r.0)).collect();
                self.choice(ui, p, st, Key::Ratio, &v);
                self.head(ui, p, "Keep");
                let _ = ratio;
                self.choice(ui, p, st, Key::At, &[(0, "Top, left"), (1, "Middle"), (2, "End")]);
            }
            Step::Turn { .. } => {
                self.head(ui, p, "Turn right");
                self.choice(ui, p, st, Key::Turns, &[(0, "None"), (1, "90°"), (2, "180°"), (3, "270°")]);
                self.toggle(ui, p, st, Key::MirrorX, "Mirror left and right");
                self.toggle(ui, p, st, Key::MirrorY, "Mirror top and bottom");
                p.gap(6.0);
            }
            Step::Mark(m) => {
                self.head(ui, p, "Words or logo");
                if let Some(l) = &m.logo {
                    self.chosen(ui, p, Icon::Photo, &files::name(l), Op::PickLogo(st), Op::ClearLogo(st));
                } else {
                    self.input(ui, p, st, Key::MarkText, "Your name or shop", "");
                    self.wide(ui, p, Icon::Photo, "Use a logo instead…", Op::PickLogo(st));
                }
                self.head(ui, p, "Place");
                self.spots(ui, p, st, m.place);
                self.slider(ui, p, st, Key::MarkSize, "Size", &format!("{:.0}%", m.size * 100.0));
                self.slider(ui, p, st, Key::MarkStrength, "Strength", &format!("{:.0}%", m.strength * 100.0));
                if m.logo.is_none() {
                    self.choice(ui, p, st, Key::MarkDark, &[(0, "White words"), (1, "Black words")]);
                }
            }
        }
    }
    /// Cards with the shape of every place where pictures are posted.
    fn places(&mut self, ui: &mut Ui, p: &mut Pen, st: u8, on: u8) {
        let th = ui.th;
        let w = (p.w - 6.0) / 2.0;
        for (i, s) in SOCIAL.iter().enumerate() {
            let r = rect(p.x + (i % 2) as f32 * (w + 6.0), p.y + (i / 2) as f32 * 62.0, w, 56.0);
            let act = Act::Pick(st, Key::Place, i as u8);
            let (hv, _) = ui.feel(act);
            let is = i as u8 == on;
            ui.d.fill(r, th.ink, if is { th.f2 } else { th.f1 * mix(0.8, 1.4, hv) }, 12.0);
            if is {
                ui.d.ring(r.x, r.y, r.w, r.h, self.tool.hue(), 1.0, 12.0, 1.7);
            }
            let k = 26.0 / s.w.max(s.h) as f32;
            let (sw, sh) = (s.w as f32 * k, s.h as f32 * k);
            ui.d.ring(r.x + 20.0 - sw / 2.0, r.y + 28.0 - sh / 2.0, sw, sh, th.ink, if is { 1.0 } else { 0.6 }, 3.0, 1.6);
            let (a, b) = s.name.split_once(' ').unwrap_or((s.name, ""));
            ui.d.fit(a, r.x + 39.0, r.y + 16.0, w - 44.0, 12.0, 600, th.ink, 1.0);
            ui.d.fit(if b.is_empty() { "Video cover" } else { b }, r.x + 39.0, r.y + 29.5, w - 44.0, 11.0, 400, th.ink, 0.85);
            ui.d.num(&format!("{}×{}", s.w, s.h), r.x + 39.0, r.y + 43.0, 10.5, 400, th.ink, 0.6, 0.0);
            seen(ui, r, p.inside, act, "");
        }
        p.gap(SOCIAL.len().div_ceil(2) as f32 * 62.0 + 6.0);
    }
    fn spots(&mut self, ui: &mut Ui, p: &mut Pen, st: u8, on: u8) {
        let th = ui.th;
        let box_ = rect(p.x, p.y, 126.0, 84.0);
        ui.d.fill(box_, th.ink, th.f1, 12.0);
        for i in 0..9u8 {
            let c = rect(box_.x + (i % 3) as f32 * 42.0, box_.y + (i / 3) as f32 * 28.0, 42.0, 28.0);
            let act = Act::Pick(st, Key::MarkSpot, i);
            let (hv, k) = ui.feel(act);
            let (cx, cy) = c.mid();
            let w = if i == on { 24.0 } else { 7.0 + 5.0 * hv };
            ui.d.b(cx - w * k / 2.0, cy - 3.5, w * k, 7.0, if i == on { self.tool.hue() } else { th.ink }, if i == on { 1.0 } else { 0.45 }, 3.5);
            seen(ui, c, p.inside, act, "");
        }
        let w = ui.d.text.width("Everywhere", 12.5, 600) + 24.0;
        self.chip(ui, rect(box_.right() + 12.0, box_.y + 27.0, w, 30.0), "Everywhere", on == 9, Act::Pick(st, Key::MarkSpot, 9), p.inside);
        p.gap(96.0);
    }
    fn formats(&mut self, ui: &mut Ui, p: &mut Pen, same: bool) {
        let mut v: Vec<(usize, &str)> = if same { vec![(0, "Same as before"), (1, "Auto")] } else { vec![] };
        v.extend(Format::all().iter().enumerate().map(|(i, f)| (i + 2, f.name())));
        self.choice(ui, p, 0, Key::Format, &v);
    }
    fn out_panel(&mut self, ui: &mut Ui, p: &mut Pen, tool: Tool) {
        let out = self.rec().out.clone();
        self.head(ui, p, "Save as");
        self.formats(ui, p, tool != Tool::Convert);
        if out.format == Some(Format::Auto) {
            self.note(ui, p, "JPEG, or PNG when parts of the picture are see-through.");
        }
        let lossy = out.format.is_none_or(Format::lossy);
        if lossy {
            self.slider(ui, p, 0, Key::Quality, if out.most > 0 { "Quality at most" } else { "Quality" }, &format!("{}%", out.quality));
        }
        if matches!(tool, Tool::Convert | Tool::Compress) {
            self.step_panel(ui, p, 0);
        }
        self.head(ui, p, "Largest file");
        self.choice(ui, p, 0, Key::Most, &[(0, "Any"), (1, "200 KB"), (2, "500 KB"), (3, "1 MB"), (4, "2 MB")]);
        self.input(ui, p, 0, Key::MostKb, "Another limit", "KB");
        if out.most > 0 {
            self.note(ui, p, &format!("WizLab looks for the best quality under {}. If that is not enough, the picture gets fewer pixels.", files::size(out.most)));
        }
    }
    fn names(&mut self, ui: &mut Ui, p: &mut Pen) {
        self.input(ui, p, 0, Key::Names, "Same name", "");
        self.note(ui, p, "{name} old name   {n} {nn} {nnn} number\n{date} day   {w} {h} size");
        self.count(ui, p, 0, Key::First, "First number");
    }

    fn recipe_panel(&mut self, ui: &mut Ui, p: &mut Pen) {
        let th = ui.th;
        self.rec();
        let names: Vec<String> = self.set.recipes.iter().map(|r| if r.name.trim().is_empty() { "Untitled".into() } else { r.name.clone() }).collect();
        let (mut x, mut y) = (p.x, p.y);
        for (i, n) in names.iter().enumerate() {
            let n = ui.d.short(n, p.w - 30.0, 12.5, 600).into_owned();
            let w = ui.d.text.width(&n, 12.5, 600) + 22.0;
            if x + w > p.x + p.w + 0.5 && x > p.x {
                (x, y) = (p.x, y + 34.0);
            }
            self.chip(ui, rect(x, y, w, 29.0), &n, i == self.set.recipe, Act::Do(Op::Recipe(i as u8)), p.inside);
            x += w + 5.0;
        }
        if x + 29.0 > p.x + p.w {
            (x, y) = (p.x, y + 34.0);
        }
        let plus = rect(x, y, 29.0, 29.0);
        ui.button(plus, Icon::Plus, 16.0, Act::Do(Op::NewRecipe), true, 1.0, "");
        ui.zones.pop();
        seen(ui, plus, p.inside, Act::Do(Op::NewRecipe), "New recipe");
        p.y = y + 41.0;

        let r = p.row(34.0);
        self.input_at(ui, rect(r.x, r.y, r.w - 40.0, r.h), 0, Key::RecipeName, "Name", "", p.inside);
        let b = rect(r.right() - 34.0, r.y, 34.0, 34.0);
        ui.button(b, Icon::Bin, 17.0, Act::Do(Op::AskDropRecipe), false, 0.85, "");
        ui.zones.pop();
        seen(ui, b, p.inside, Act::Do(Op::AskDropRecipe), "Delete this recipe");
        p.gap(12.0);

        let steps = self.rec().steps.clone();
        for (i, s) in steps.iter().enumerate() {
            let t = match s { Step::Resize(_) => Tool::Resize, Step::Social { .. } => Tool::Social, Step::Crop { .. } => Tool::Crop, Step::Turn { .. } => Tool::Turn, Step::Mark(_) => Tool::Mark };
            let r = p.row(34.0);
            ui.d.fill(r, t.hue(), 0.9, 10.0);
            let ink = deep(t.hue());
            ui.d.num(&format!("{}", i + 1), r.x + 16.0, r.y + 17.0, 13.0, 700, ink, 1.0, 0.5);
            ui.d.icon(t.about().2, r.x + 37.0, r.y + 17.0, 17.0, ink, 1.0);
            ui.d.text(t.name(), r.x + 53.0, r.y + 17.0, 13.0, 700, ink, 1.0);
            for (k, icon, op, tip) in [(0.0, Icon::Close, Op::DropStep(i as u8), "Take this step out"), (1.0, Icon::Up, Op::LiftStep(i as u8), "Do this step earlier")] {
                if k == 1.0 && i == 0 {
                    continue;
                }
                let c = rect(r.right() - 30.0 * (k + 1.0), r.y + 2.0, 30.0, 30.0);
                let (hv, kk) = ui.feel(Act::Do(op));
                ui.d.icon_k(icon, c.x + 15.0, c.y + 15.0, 14.0, kk, ink, mix(0.7, 1.0, hv));
                seen(ui, c, p.inside, Act::Do(op), tip);
            }
            p.gap(8.0);
            self.step_panel(ui, p, i as u8);
            p.gap(6.0);
        }
        self.head(ui, p, "Add a step");
        let (mut x, mut y) = (p.x, p.y);
        for (i, t) in [Tool::Resize, Tool::Social, Tool::Crop, Tool::Turn, Tool::Mark].into_iter().enumerate() {
            let w = ui.d.text.width(t.name(), 12.5, 600) + 38.0;
            if x + w > p.x + p.w + 0.5 {
                (x, y) = (p.x, y + 34.0);
            }
            let r = rect(x, y, w, 29.0);
            let act = Act::Do(Op::AddStep(i as u8));
            let (hv, k) = ui.feel(act);
            ui.d.fill(r, th.ink, mix(th.f1, th.f2, hv), 14.5);
            ui.d.dot(x + 15.0, y + 14.5, 9.0 * (1.0 + (1.0 - k) * 4.0), t.hue(), 1.0);
            ui.d.text(t.name(), x + 26.0, y + 14.5, 12.5, 600, th.ink, 1.0);
            seen(ui, r, p.inside, act, "");
            x += w + 5.0;
        }
        p.y = y + 43.0;
        self.out_panel(ui, p, Tool::Recipes);
        self.head(ui, p, "Names");
        self.names(ui, p);
        self.toggle(ui, p, 0, Key::AtOnce, "Start when pictures are dropped");
        p.gap(8.0);
        self.head(ui, p, "Watched folder");
        self.toggle(ui, p, 0, Key::Watching, "Do this to every new picture in");
        let n = self.set.watch.as_ref().map_or("Choose a folder…".to_string(), |w| files::name(w));
        self.wide(ui, p, Icon::Folder, &n, Op::PickWatch);
        let other = self.set.watching && self.set.watch_with != self.set.recipe;
        let s = if other { format!("This folder is in use by “{}”. Switching it on here moves it to this recipe.", names.get(self.set.watch_with).map_or("", |s| s)) } else { "Works while WizLab is open. Pictures that are in the folder already are left alone.".into() };
        self.note(ui, p, &s);
    }

    fn split_panel(&mut self, ui: &mut Ui, p: &mut Pen) {
        self.head(ui, p, "Cut by");
        self.choice(ui, p, 0, Key::SplitBy, &[(0, "Number"), (1, "Width")]);
        if self.set.split.2 { self.count(ui, p, 0, Key::SplitWide, "Width of each, px") } else { self.count(ui, p, 0, Key::SplitCount, "Slides") }
        self.head(ui, p, "When it does not come out even");
        self.choice(ui, p, 0, Key::SplitPad, &[(0, "Fill the last"), (1, "Trim the sides")]);
        self.head(ui, p, "Save as");
        self.choice(ui, p, 0, Key::SplitJpeg, &[(0, "PNG"), (1, "JPEG")]);
        self.note(ui, p, "The slides of every picture go into a folder of their own.");
    }
    fn private_panel(&mut self, ui: &mut Ui, p: &mut Pen) {
        self.head(ui, p, "Taken out");
        let th = ui.th;
        for s in ["Where it was taken (GPS)", "Phone or camera, and its settings", "Date and time", "Editing notes and comments", "Clips and second pictures inside"] {
            let r = p.row(26.0);
            ui.d.icon(Icon::Check, r.x + 9.0, r.y + 13.0, 15.0, self.tool.hue(), 1.0);
            ui.d.fit(s, r.x + 25.0, r.y + 13.0, r.w - 26.0, 13.0, 500, th.ink, 1.0);
        }
        p.gap(12.0);
        self.note(ui, p, "JPEG, PNG and WebP keep every pixel as it is. HEIC and other kinds are written anew as high-quality copies.");
        self.note(ui, p, "The originals still hold their data, so share the new copies.");
    }
    fn missing(&mut self, ui: &mut Ui, p: &mut Pen, what: &str) {
        let s = if cfg!(target_os = "macos") { format!("{what} is not on this Mac yet. In Terminal: brew install {}", if what == "yt-dlp" { "yt-dlp ffmpeg" } else { "ffmpeg" }) } else { format!("{what} is missing. Install WizLab again.") };
        let r = p.row(26.0);
        ui.d.icon(Icon::Warn, r.x + 9.0, r.y + 11.0, 16.0, REC, 1.0);
        ui.d.text("One thing is missing", r.x + 25.0, r.y + 11.0, 13.0, 600, ui.th.ink, 1.0);
        self.note(ui, p, &s);
    }
    fn gif_panel(&mut self, ui: &mut Ui, p: &mut Pen) {
        if !self.helpers.0 {
            self.missing(ui, p, "ffmpeg");
        }
        self.head(ui, p, "Longest edge");
        let e: Vec<String> = GIF_EDGES.iter().map(|e| e.to_string()).collect();
        self.choice(ui, p, 0, Key::GifEdge, &e.iter().enumerate().map(|(i, s)| (i, s.as_str())).collect::<Vec<_>>());
        self.head(ui, p, "Pictures per second");
        let e: Vec<String> = GIF_FPS.iter().map(|e| e.to_string()).collect();
        self.choice(ui, p, 0, Key::GifFps, &e.iter().enumerate().map(|(i, s)| (i, s.as_str())).collect::<Vec<_>>());
        self.toggle(ui, p, 0, Key::GifForever, "Play again and again");
        p.gap(8.0);
        if let Some(b) = &self.big {
            let s = if b.gif.is_some() { "Back to the video" } else if b.making { "Making a preview…" } else { "Preview" };
            self.wide(ui, p, if b.gif.is_some() { Icon::Stop } else { Icon::Play }, s, Op::PlayGif);
            if let Some(g) = self.big.as_ref().and_then(|b| b.gif.as_ref()) {
                let s = format!("About {} when it is saved.", files::size(g.size));
                self.note(ui, p, &s);
            }
        }
        self.note(ui, p, "Pull the ends of the film strip to choose the moment, up to 30 seconds.");
    }
    fn video_panel(&mut self, ui: &mut Ui, p: &mut Pen) {
        if !self.helpers.0 {
            self.missing(ui, p, "ffmpeg");
        }
        self.head(ui, p, "Largest file");
        self.choice(ui, p, 0, Key::VidMost, &[(0, "Any"), (1, "8 MB"), (2, "16 MB"), (3, "25 MB"), (4, "64 MB")]);
        self.input(ui, p, 0, Key::VidMb, "Another limit", "MB");
        if self.set.video.0 == 0 {
            self.slider(ui, p, 0, Key::VidQuality, "Quality", &format!("{:.0}%", self.set.video.3 * 100.0));
        } else {
            self.note(ui, p, &format!("The video is made to fit under {}. 16 MB suits WhatsApp.", files::size(self.set.video.0)));
        }
        self.head(ui, p, "Longest edge");
        self.choice(ui, p, 0, Key::VidEdge, &[(0, "Original"), (1, "1920"), (2, "1280"), (3, "960"), (4, "640")]);
        self.toggle(ui, p, 0, Key::VidSound, "Keep the sound");
        p.gap(8.0);
        self.note(ui, p, "Pull the ends of the film strip to keep only a part. The result is an MP4 that plays everywhere.");
    }
    fn download_panel(&mut self, ui: &mut Ui, p: &mut Pen) {
        if !self.helpers.1 {
            self.missing(ui, p, "yt-dlp");
        } else if !self.helpers.0 {
            self.missing(ui, p, "ffmpeg");
        }
        let kind = self.set.how.kind;
        self.head(ui, p, "Save as");
        let v: Vec<_> = download::Kind::ALL.iter().enumerate().map(|(i, k)| (i, k.name())).collect();
        self.choice(ui, p, 0, Key::Kind, &v);
        self.note(ui, p, kind.about());
        if !kind.sound() {
            self.head(ui, p, "Best picture up to");
            self.choice(ui, p, 0, Key::Lines, &[(0, "Any"), (1, "4K"), (2, "1440p"), (3, "1080p"), (4, "720p"), (5, "480p")]);
            self.head(ui, p, "Subtitles");
            self.choice(ui, p, 0, Key::Subs, &[(0, "Off"), (1, "Malay"), (2, "English"), (3, "Both")]);
        }
        self.toggle(ui, p, 0, Key::Playlist, "Every video of a playlist");
        self.toggle(ui, p, 0, Key::Part, "Only a part");
        if self.set.how.part.is_some() {
            let r = p.row(34.0);
            let w = (r.w - 24.0) / 2.0;
            self.input_at(ui, rect(r.x, r.y, w, r.h), 0, Key::PartFrom, "0:00", "from", p.inside);
            ui.d.text_at("–", r.x + r.w / 2.0, r.y + 17.0, 13.0, 500, ui.th.ink, INK2, 0.5);
            self.input_at(ui, rect(r.x + w + 24.0, r.y, w, r.h), 0, Key::PartTo, "0:30", "to", p.inside);
            p.gap(8.0);
            self.note(ui, p, "The same part is taken out of every link.");
        }
        p.gap(6.0);
        self.note(ui, p, "Works with public videos. Protected (DRM) videos and ones that need an account cannot be downloaded. Save only what you may use.");
    }
    fn qr_panel(&mut self, ui: &mut Ui, p: &mut Pen) {
        self.choice(ui, p, 0, Key::QrKind, &[(0, "Link"), (1, "WiFi"), (2, "WhatsApp")]);
        match self.set.qr.kind {
            0 => self.input(ui, p, 0, Key::QrLink, "yourshop.com", ""),
            1 => {
                self.input(ui, p, 0, Key::QrWifi, "Name of the network", "");
                self.input(ui, p, 0, Key::QrPass, "Password, empty if open", "");
                self.toggle(ui, p, 0, Key::QrHidden, "Hidden network");
                self.note(ui, p, "The code is made on this computer. Anyone who scans it can join.");
            }
            _ => {
                self.input(ui, p, 0, Key::QrPhone, "012-345 6789", "");
                self.input(ui, p, 0, Key::QrMessage, "Message, if you like", "");
                self.note(ui, p, "A number that begins with 0 is taken as Malaysian. For others begin with + and the country.");
            }
        }
        p.gap(4.0);
        self.head(ui, p, "Logo in the middle");
        if let Some(l) = self.set.qr.logo.clone() {
            self.chosen(ui, p, Icon::Photo, &files::name(&l), Op::PickQrLogo, Op::ClearQrLogo);
        } else {
            self.wide(ui, p, Icon::Photo, "Choose a logo…", Op::PickQrLogo);
        }
        self.head(ui, p, "Colour");
        let th = ui.th;
        for (i, (name, c)) in INKS.iter().enumerate() {
            let act = Act::Pick(0, Key::QrInk, i as u8);
            let (hv, k) = ui.feel(act);
            let (x, y) = (p.x + 18.0 + i as f32 * 42.0, p.y + 16.0);
            if self.set.qr.ink as usize == i {
                ui.d.ring(x - 16.0, y - 16.0, 32.0, 32.0, th.ink, 1.0, 16.0, 2.0);
            }
            ui.d.dot(x, y, (23.0 + hv * 2.0) * k, c.map(|v| v as f32 / 255.0), 1.0);
            ui.d.ring(x - 12.0, y - 12.0, 24.0, 24.0, th.ink, 0.25, 12.0, 1.0);
            seen(ui, rect(x - 18.0, y - 18.0, 36.0, 36.0), p.inside, act, name);
        }
        p.gap(44.0);
        self.choice(ui, p, 0, Key::QrRound, &[(0, "Squares"), (1, "Dots")]);
        self.wide(ui, p, Icon::Paste, "Copy the picture", Op::CopyQr);
        self.note(ui, p, "Every code is read back before it is shown, so what you see can be scanned.");
    }
}
