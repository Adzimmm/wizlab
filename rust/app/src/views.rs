//! The window around the tools, and the pages that are not a tool. The arrangement is that of WizLab for Mac; the glass is new.

use crate::app::*;
use crate::gfx::*;
use crate::parts::*;
use crate::store::{Look as Mode, now};
use crate::ui::*;
use std::sync::atomic::Ordering::Relaxed;
use wizlab_engine::files;

/// The middle of the bar with the icons, and of the two buttons in the corner.
const RAIL_MID: f32 = 43.0;
const BAR_MID: f32 = 31.0;
const LEFT: f32 = 86.0;
const DOCK: f32 = 60.0;
/// The bar with the icons at the bottom of a phone.
const NAV: f32 = 60.0;

pub const HERE: &str = if cfg!(target_os = "macos") { "this Mac" } else if cfg!(target_os = "android") { "this phone" } else { "this computer" };
pub const SHOW: &str = if cfg!(target_os = "macos") { "Show in Finder" } else if cfg!(target_os = "android") { "Open" } else { "Show in folder" };

const RAIL: [(Icon, &str, Op); 7] = [
    (Icon::House, "Overview", Op::Home), (Icon::Qr, "QR Maker", Op::Open(Tool::Qr)), (Icon::Photos, "Image Tools", Op::Hub),
    (Icon::DownCircle, "Media Downloader", Op::Open(Tool::Download)), (Icon::Palette, "Color Studio", Op::Open(Tool::Color)),
    (Icon::History, "History", Op::History), (Icon::Sliders, "Settings", Op::Settings),
];

/// The largest box of this shape inside another, in the middle.
pub fn inside(r: Rect, w: f32, h: f32) -> Rect {
    let k = (r.w / w.max(1.0)).min(r.h / h.max(1.0));
    let (w, h) = (w * k, h * k);
    rect(r.x + (r.w - w) / 2.0, r.y + (r.h - h) / 2.0, w, h)
}
pub fn clock(t: f64) -> String {
    format!("{}:{:04.1}", (t / 60.0) as u64, t % 60.0)
}
pub fn plural(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}
fn ago(t: u64) -> String {
    match now().saturating_sub(t) {
        0..60 => "Just now".into(),
        s @ 60..3600 => format!("{} min ago", s / 60),
        s @ 3600..86400 => format!("{} h ago", s / 3600),
        s => plural((s / 86400) as usize, "day") + " ago",
    }
}

/// The title of a page.
pub fn heading(ui: &mut Ui, p: &mut Pen, name: &str, sub: &str) {
    let th = ui.th;
    // where there is no room beside each other, there is below
    let lines = if p.w < 400.0 { ui.wrap(sub, p.w, 13.0, 400) } else { vec![sub.to_string()] };
    let r = p.row(56.0 + 18.0 * (lines.len().max(1) - 1) as f32);
    squeeze(ui, name, r.x, r.y + 17.0, r.w, 30.0, 700);
    for (i, l) in lines.iter().enumerate() {
        ui.d.fit(l, r.x, r.y + 45.0 + 18.0 * i as f32, r.w, 13.0, 400, th.ink, INK2);
    }
}

impl App {
    fn layout(&mut self) {
        let (w, h) = (self.w, self.h);
        let dock = mix(h + 20.0, h - 8.0 - DOCK, self.mo.dock.v);
        if self.phone() {
            let (top, low) = self.edge;
            let nav = h - low - 8.0 - NAV;
            self.g = Geo {
                rail: rect(8.0, nav, w - 16.0, NAV),
                // it goes up with the page, or it would lie on what is read
                top: rect(w - 8.0 - 142.0, top + BAR_MID - 23.0 - self.scroll, 142.0, 46.0),
                dock: rect(8.0, mix(h + 20.0, nav - 8.0 - DOCK, self.mo.dock.v), w - 16.0, DOCK),
                page: rect(0.0, top + 48.0, w, h - top - 48.0),
            };
            return;
        }
        // the window's own buttons stand free, and the rail begins under them
        let rail = if self.lights { 38.0 } else { 8.0 };
        self.g = Geo {
            rail: rect(8.0, rail, 70.0, h - 8.0 - rail),
            top: rect(w - 8.0 - 88.0, BAR_MID - 23.0, 88.0, 46.0),
            dock: rect(LEFT, dock, w - LEFT - 8.0, DOCK),
            page: rect(LEFT, 48.0, w - LEFT - 8.0, h - 48.0),
        };
    }
    /// A column in the middle of the page that is not wider than `max`.
    pub fn column(&mut self, max: f32, sp: f32) -> Pen {
        let g = self.g.page;
        let pad = if self.phone() { 16.0 } else if g.w < 900.0 { 22.0 } else { 36.0 };
        let w = (g.w - 2.0 * pad).min(max);
        Pen::new(g.x + (g.w - w) / 2.0, g.y + 24.0 - self.scroll, w, sp)
    }
    /// What was drawn until `p` is the whole page; this is how far it scrolls.
    pub fn finish(&mut self, p: &Pen) {
        let below = if self.mo.dock.to > 0.5 { DOCK + 30.0 } else { 30.0 } + if self.phone() { NAV + self.edge.1 } else { 0.0 };
        self.most = (p.y + self.scroll + below - self.h).max(0.0);
        if self.scroll > self.most {
            self.scroll = self.most;
            self.relay = true;
        }
    }
    pub fn progress(&self) -> f32 {
        let Some(b) = &self.batch else { return 0.0 };
        let part: f32 = self.items.iter().map(|i| &i.state).chain(self.links.iter().map(|l| &l.state)).map(|s| if let State::Busy(p) = s { p.max(0.0) } else { 0.0 }).sum();
        ((b.done as f32 + part) / b.total.max(1) as f32).clamp(0.0, 1.0)
    }

    pub fn compose(&mut self, ui: &mut Ui) {
        ui.th = Theme::at(self.mo.dark.v.clamp(0.0, 1.0), self.sys_solid, self.set.accent);
        self.layout();
        (self.card_no, self.menu_at) = (0, None);
        ui.zones.clear();
        ui.d.begin(self.w, self.h);
        ui.zone(rect(0.0, 0.0, self.w, self.h), Act::Page, "");
        // no bar is there, but the window can still be taken at its upper edge
        ui.zone(rect(0.0, 0.0, self.w, 48.0), Act::Bar, "");
        self.draw_glow(ui);

        // the page, whose cards bend the light behind them
        ui.d.stage();
        ui.d.fade = self.mo.page.v.clamp(0.0, 1.0);
        let small = self.phone();
        if small {
            // nothing of it may be seen behind the clock, nor between and below the bars
            let end = if self.mo.dock.v > 0.5 { self.g.dock } else { self.g.rail };
            ui.d.clip(rect(0.0, self.edge.0, self.w, end.y + end.h * 0.6 - self.edge.0), 34.0, 14.0);
        }
        match self.view {
            View::Home => self.draw_home(ui),
            View::Hub => self.draw_hub(ui),
            View::Tool(t) => self.draw_tool(ui, t),
            View::History => self.draw_history(ui),
            View::Settings => self.draw_settings(ui),
        }
        ui.d.fade = 1.0;
        if small {
            ui.d.unclip();
        }
        // it melts away before it reaches the upper edge, and the lower one
        let th = ui.th;
        let a = (self.scroll / 30.0).min(1.0) * if small { 0.0 } else { 0.9 };
        let x = LEFT - 8.0;
        ui.d.fade(x, 0.0, self.w, 54.0 + self.edge.0, th.bg, a, 0.0, true);
        let a = ((self.most - self.scroll) / 30.0).clamp(0.0, 1.0) * if small { 0.0 } else { self.mo.dock.v.clamp(0.0, 1.0) * 0.9 };
        ui.d.fade(x, self.h - 80.0 - self.edge.1, self.w, 80.0 + self.edge.1, th.bg, 0.0, a, true);

        // the bars, over the page
        ui.d.stage();
        self.draw_rail(ui);
        self.draw_top(ui);
        if self.mo.dock.v > 0.01 {
            self.draw_dock(ui);
        }

        ui.d.stage();
        self.draw_drop(ui);
        self.draw_hint(ui);
        self.draw_lens(ui);
        self.draw_menu(ui);
        self.draw_toast(ui);
        self.draw_sheet(ui);
        self.draw_tip(ui);
        ui.d.end();
    }

    /// Soft light in the colour the person chose, far behind everything.
    fn draw_glow(&mut self, ui: &mut Ui) {
        let (th, w, h) = (ui.th, self.w, self.h);
        let k = mix(0.2, 0.3, th.dark);
        let other = [0.42, 0.3, 0.95];
        for (x, y, s, c, a) in [(w * 0.9, h * 0.02, 620.0, th.accent, k), (w * 0.3, h * 0.98, 640.0, other, k * 0.7), (w * 0.98, h * 0.86, 460.0, [0.95, 0.4, 0.5], k * 0.45), (w * 0.2, h * 0.1, 440.0, th.accent, k * 0.5)] {
            ui.d.soft(x - s / 2.0, y - s / 2.0, s, s, c, a, s / 2.0, s * 0.42);
        }
    }

    /* ───────── around the page ───────── */

    fn draw_rail(&mut self, ui: &mut Ui) {
        let th = ui.th;
        let g = self.g.rail;
        ui.d.glass(&[Melt { r: g, round: 22.0, frost: 1.0, tint: th.panel }], PANEL, &th, Look::default());
        ui.zone(g, Act::Bar, "");
        if self.phone() {
            let (w, cy, on) = ((g.w - 20.0) / 5.0, g.y + g.h / 2.0, self.mo.rail.v);
            let x = |i: f32| g.x + 10.0 + (i + 0.5) * w;
            // the last two are in the corner at the top, so the mark goes away for them
            ui.d.fill(rect(x(on.min(4.0)) - 33.0, cy - 23.0, 66.0, 46.0), th.accent, 0.16 * (5.0 - on).clamp(0.0, 1.0), 17.0);
            for (i, (icon, _, op)) in RAIL.into_iter().take(5).enumerate() {
                let (_, k) = ui.feel(Act::Do(op));
                let near = 1.0 - (on - i as f32).abs().min(1.0);
                // the one that is open says its name
                ui.d.icon_k(icon, x(i as f32), cy - 7.0 * near, mix(23.0, 20.0, near), k, blend(th.ink, th.accent, near), mix(0.78, 1.0, near));
                if near > 0.02 {
                    ui.d.text_at(["Home", "QR", "Images", "Download", "Colors"][i], x(i as f32), cy + 12.0, 10.5, 600, th.accent, near, 0.5);
                }
                ui.zone(rect(x(i as f32) - w / 2.0, g.y, w, g.h), Act::Do(op), "");
            }
            return;
        }
        let top = g.y + 12.0;
        let logo = rect(RAIL_MID - 19.0, top, 38.0, 38.0);
        self.draw_logo(ui, logo);
        ui.zone(logo, Act::Do(Op::Home), concat!("WizLab ", env!("CARGO_PKG_VERSION"), " · by Adzim"));
        // the line stands before the last two
        let y = |i: f32| top + 76.0 + i * 47.0 + (i - 4.0).clamp(0.0, 1.0) * 14.0;
        let on = self.mo.rail.v;
        ui.d.fill(rect(RAIL_MID - 21.0, y(on) - 20.0, 42.0, 40.0), th.accent, 0.16, 13.0);
        ui.d.b(RAIL_MID - 13.0, (y(4.0) + y(5.0)) / 2.0, 26.0, 1.0, th.ink, 0.14, 0.0);
        for (i, (icon, name, op)) in RAIL.into_iter().enumerate() {
            let r = rect(RAIL_MID - 21.0, y(i as f32) - 20.0, 42.0, 40.0);
            let act = Act::Do(op);
            let (hv, k) = ui.feel(act);
            let near = 1.0 - (on - i as f32).abs().min(1.0);
            ui.d.fill(r, th.ink, th.f1 * hv * (1.0 - near), 13.0);
            ui.d.icon_k(icon, RAIL_MID, r.y + 20.0, 21.0, k, blend(th.ink, th.accent, near), mix(mix(0.74, 1.0, hv), 1.0, near));
            ui.zone(r, act, name);
        }
    }
    /// Two buttons in the corner; there is no bar.
    fn draw_top(&mut self, ui: &mut Ui) {
        let th = ui.th;
        let g = self.g.top;
        ui.d.glass(&[Melt { r: g, round: g.h / 2.0, frost: 1.0, tint: th.plate }], PILL, &th, Look::default());
        ui.zone(g, Act::Bar, "");
        let (mid, cy) = g.mid();
        if self.phone() {
            let on = self.rail_at();
            for (i, (icon, op, at)) in [(Icon::Folder, Op::OpenFolder, 9), (Icon::History, Op::History, 5), (Icon::Sliders, Op::Settings, 6)].into_iter().enumerate() {
                let x = mid + (i as f32 - 1.0) * 44.0;
                let act = Act::Do(op);
                let (_, k) = ui.feel(act);
                if on == at {
                    ui.d.dot(x, cy, 36.0, th.accent, 0.16);
                }
                ui.d.icon_k(icon, x, cy, 19.0, k, if on == at { th.accent } else { th.ink }, if on == at { 1.0 } else { 0.8 });
                ui.zone(rect(x - 22.0, g.y, 44.0, g.h), act, "");
            }
            return;
        }
        icon_button(ui, mid - 18.0, cy, Icon::Folder, 17.0, Act::Do(Op::OpenFolder), 0.85, "Open the folder for new files");
        icon_button(ui, mid + 18.0, cy, Icon::Sliders, 17.0, Act::Do(Op::Settings), 0.85, "Settings");
    }
    /// The way back from a tool to all of them, over its title.
    pub fn way_back(&mut self, ui: &mut Ui, p: &Pen) {
        if self.rail_at() != 2 {
            return;
        }
        let th = ui.th;
        let act = Act::Do(Op::Leave);
        let (hv, _) = ui.feel(act);
        let y = p.y - 15.0;
        let w = ui.d.text.width("Image Tools", 13.0, 500);
        ui.d.icon(Icon::Left, p.x + 6.0, y, 14.0, blend(th.ink, th.accent, hv), mix(0.7, 1.0, hv));
        ui.d.text("Image Tools", p.x + 18.0, y, 13.0, 500, blend(th.ink, th.accent, hv), mix(INK2, 1.0, hv));
        ui.zone(rect(p.x - 6.0, y - 14.0, w + 32.0, 28.0), act, "Back to tools");
    }

    /// What goes on at the left, the button that does the work at the right.
    fn draw_dock(&mut self, ui: &mut Ui) {
        let th = ui.th;
        let g = self.g.dock;
        ui.d.glass(&[Melt { r: g, round: 22.0, frost: 1.0, tint: th.panel }], PANEL, &th, Look { sh: 0.7, ..Default::default() });
        ui.zone(g, Act::Wall, "");
        let cy = g.y + DOCK / 2.0;
        let (x, mut right) = (g.x + 22.0, g.right() - 12.0);
        let tip = if cfg!(target_os = "macos") { "⌘R" } else { "Ctrl+R" };
        if let Some(b) = &self.batch {
            let stop = b.halt.load(Relaxed);
            let s = if stop { "Stopping…".to_string() } else { format!("{} · {} of {}", b.tool.name(), (b.done + 1).min(b.total), b.total) };
            let label = if stop { "Stopping…" } else { "Cancel" };
            let w = main_w(ui, label);
            let act = if stop { Act::Wall } else { Act::Do(Op::Run) };
            main_button(ui, rect(right - w, cy - 19.0, w, 38.0), Icon::Stop, label, act, !stop, "");
            let v = self.progress();
            let end = right - w - 20.0;
            ui.d.fit(&s, x, cy - 8.0, end - x - 50.0, 13.0, 600, th.ink, 1.0);
            ui.d.num(&format!("{:.0}%", v * 100.0), end, cy - 8.0, 12.0, 500, th.ink, INK2, 1.0);
            return bar(ui, rect(x, cy + 8.0, end - x, 5.0), v, th.accent, self.now);
        }
        let View::Tool(t) = self.view else { return };
        let n = self.shown().count();
        let waiting = self.links.iter().filter(|l| !matches!(l.state, State::Done(..))).count();
        let typed = self.fields.get(&(0, Key::Links)).is_some_and(|f| !f.text.trim().is_empty());
        let over = self.over.clone().filter(|o| o.0 == t && !o.1.is_empty());
        let path = over.as_ref().and_then(|o| o.2.clone());

        // for one video, the button goes from a preview to the file
        let one = if t == Tool::Gif && n == 1 { self.big.as_ref() } else { None };
        let (label, icon, op, ready) = match one {
            Some(_) if path.is_some() => ("Show GIF".to_string(), Icon::Folder, Op::Reveal, true),
            Some(b) if b.gif.is_some() => ("Save GIF".into(), Icon::Save, Op::Run, true),
            Some(b) => (if b.making { "Generating preview…" } else { "Generate GIF preview" }.into(), Icon::Sparkles, Op::PlayGif, !b.making),
            None => {
                let s = match t { Tool::Gif if n > 1 => format!("Save {n} GIFs"), Tool::Video if n > 1 => format!("Compress {n} Videos"), Tool::Download if waiting > 1 => format!("Download {waiting} links"), Tool::Download => format!("Download {}", self.set.how.kind.name()), _ => t.about().verb.to_string() };
                (s, Icon::Save, Op::Run, match t { Tool::Qr => self.qr.is_some(), Tool::Download => waiting > 0 || typed, _ => n > 0 })
            }
        };
        // a phone has no room for every word; the tick and the icons say the rest
        let small = self.phone();
        let label = if small && path.is_some() && op == Op::Run && t != Tool::Download { label.split(' ').next().unwrap_or_default().to_string() } else { label };
        let more = |ui: &mut Ui, right: f32, icon: Icon, s: &'static str, op: Op, tip: &'static str| {
            if small {
                icon_button(ui, right - 17.0, cy, icon, 18.0, Act::Do(op), 1.0, s);
                right - 42.0
            } else {
                soft_right(ui, right, cy, (op != Op::Clear).then_some(icon), s, Act::Do(op), tip)
            }
        };
        let w = main_w(ui, &label);
        main_button(ui, rect(right - w, cy - 19.0, w, 38.0), icon, &label, if ready { Act::Do(op) } else { Act::Wall }, ready, if op == Op::Run { tip } else { "" });
        right -= w + 10.0;
        if path.is_some() && op != Op::Reveal {
            right = more(ui, right, Icon::Folder, "Open Folder", Op::Reveal, SHOW);
        }
        if t == Tool::Qr && self.qr.is_some() {
            right = more(ui, right, Icon::Paste, "Copy", Op::CopyQr, "Copy the picture");
        }
        if t == Tool::Download && !self.links.is_empty() {
            right = more(ui, right, Icon::Bin, "Clear the list", Op::Clear, "");
        }
        let bytes: u64 = self.shown().map(|i| i.bytes).sum();
        let (s, good) = match &over {
            Some(o) => (if small { o.1.trim_start_matches("Done. ") } else { &o.1 }.to_string(), o.2.is_some()),
            None if t == Tool::Qr => (self.qr.map_or(if small { "No code yet." } else { "Type something to make a code." }, |_| "Ready. PNG, 1200 px.").into(), false),
            None if t == Tool::Download => (if waiting > 0 { format!("{} ready.", plural(waiting, "link")) } else { if small { "No links yet." } else { "Ready when you are." }.into() }, false),
            None if n == 0 && small => (if t == Tool::Gif || t == Tool::Video { "No video yet." } else { "No files yet." }.into(), false),
            None if n == 0 => (if t == Tool::Rename { "Choose files to begin." } else { "Choose images to begin." }.into(), false),
            None => (format!("{} · {}", plural(n, match t { Tool::Gif | Tool::Video => "video", Tool::Rename => "file", _ => "image" }), files::size(bytes)), false),
        };
        let x = if good { tick(ui, x + 8.0, cy, 17.0, true, th.good); x + 26.0 } else { x };
        ui.d.fit(&s, x, cy, right - x - 10.0, 13.0, 500, th.ink, if good { 1.0 } else { INK2 });
    }

    /// The list of a choice that is open.
    fn draw_menu(&mut self, ui: &mut Ui) {
        let Some((st, k)) = self.menu else { return };
        let Some(m) = self.menu_at.clone() else {
            // what it belonged to is not on the page any more
            self.menu = None;
            return;
        };
        let th = ui.th;
        ui.zone(rect(0.0, 0.0, self.w, self.h), Act::CloseMenu, "");
        let v = self.mo.menu.v.clamp(0.0, 1.0);
        let row = 30.0;
        let w = m.names.iter().map(|n| ui.d.text.width(&n.1, 13.0, 500)).fold(0.0, f32::max).max(m.at.w - 54.0) + 54.0;
        let h = m.names.len() as f32 * row + 12.0;
        let y = if m.at.bottom() + h + 14.0 < self.h { m.at.bottom() + 6.0 } else { (m.at.y - h - 6.0).max(8.0) };
        let r = rect((m.at.right() - w).max(8.0), y + (v - 1.0) * 6.0, w, h);
        ui.d.glass(&[Melt { r, round: 16.0, frost: 1.0, tint: [th.panel[0], th.panel[1], th.panel[2], 0.8] }], PANEL, &th, Look { a: v, sh: 0.8, ..Default::default() });
        ui.zone(r, Act::Wall, "");
        ui.d.fade = v;
        let on = self.pick_of(st, k);
        for (i, (id, name)) in m.names.iter().enumerate() {
            let b = rect(r.x + 6.0, r.y + 6.0 + i as f32 * row, w - 12.0, row);
            let act = Act::Pick(st, k, *id as u8);
            let (hv, _) = ui.feel(act);
            ui.d.fill(b, th.accent, 0.18 * hv, 10.0);
            if *id == on {
                ui.d.icon(Icon::Check, b.x + 15.0, b.y + row / 2.0, 14.0, th.accent, 1.0);
            }
            ui.d.text(name, b.x + 30.0, b.y + row / 2.0, 13.0, if *id == on { 600 } else { 500 }, th.ink, 1.0);
            ui.zone(b, act, "");
        }
        ui.d.fade = 1.0;
    }

    fn draw_toast(&mut self, ui: &mut Ui) {
        let v = self.mo.toast.v;
        let Some(t) = self.toast.as_ref().filter(|_| v > 0.01) else { return };
        let th = ui.th;
        let op = t.op;
        let bw = op.map_or(0.0, |o| soft_w(ui, false, o.0));
        let text = ui.d.short(&t.text, (self.w - if self.phone() { 64.0 } else { 120.0 } - bw).max(120.0), 13.0, 500).into_owned();
        let w = ui.d.text.width(&text, 13.0, 500) + 40.0 + if bw > 0.0 { bw + 6.0 } else { 0.0 };
        let mid = self.g.page.x + self.g.page.w / 2.0;
        let r = rect((mid - w / 2.0).min(self.w - w - 8.0).max(8.0), if self.phone() { (if self.mo.dock.to > 0.5 { self.g.dock.y } else { self.g.rail.y }).min(self.h - 16.0) - mix(20.0, 54.0, v) } else { mix(24.0, 66.0, v) }, w, 42.0);
        ui.d.glass(&[Melt { r, round: 21.0, frost: 1.0, tint: [th.panel[0], th.panel[1], th.panel[2], 0.74] }], PANEL, &th, Look { a: v.clamp(0.0, 1.0), ..Default::default() });
        ui.zone(r, Act::Wall, "");
        ui.d.fade = smooth(0.4, 0.95, v);
        ui.d.text(&text, r.x + 20.0, r.y + 21.0, 13.0, 500, th.ink, 1.0);
        if let Some((label, op)) = op {
            soft(ui, r.right() - bw - 6.0, r.y + 21.0, bw, None, label, Act::Do(op), "");
        }
        ui.d.fade = 1.0;
    }
    /// Files hang over the window.
    fn draw_drop(&mut self, ui: &mut Ui) {
        let v = self.mo.drop.v.clamp(0.0, 1.0);
        if v < 0.01 {
            return;
        }
        let th = ui.th;
        ui.d.ring(3.0, 3.0, self.w - 6.0, self.h - 6.0, th.accent, v, 14.0, 2.5);
        // the place for files says so itself, when it can be seen
        if ui.zones.iter().any(|z| z.act == Act::Do(Op::Add) && z.r.h > 80.0 && z.r.y > 20.0 && z.r.bottom() < self.h - 20.0) {
            return;
        }
        let s = match self.view { View::Tool(Tool::Qr) => "Drop to use as the logo", View::Tool(Tool::Color) => "Drop to pick its colors", View::Tool(Tool::Download) => "Drop to open in Image Tools", _ => "Drop to add your files" };
        let w = ui.d.text.width(s, 15.0, 600) + 80.0;
        let r = rect(self.g.page.x + (self.g.page.w - w) / 2.0, self.h / 2.0 - 29.0, w, 58.0);
        ui.d.glass(&[Melt { r, round: 29.0, frost: 1.0, tint: th.panel }], PANEL, &th, Look { a: v, ..Default::default() });
        ui.d.icon(Icon::Inbox, r.x + 30.0, r.y + 29.0, 21.0, th.accent, v);
        ui.d.text(s, r.x + 50.0, r.y + 29.0, 15.0, 600, th.ink, v);
    }
    fn draw_sheet(&mut self, ui: &mut Ui) {
        let v = self.mo.sheet.v;
        let Some(s) = self.sheet.as_ref().filter(|_| v > 0.01) else { return };
        let (title, text, yes, no, op, danger) = (s.title.clone(), s.text.clone(), s.yes, s.no, s.op, s.danger);
        let th = ui.th;
        let all = rect(0.0, 0.0, self.w, self.h);
        ui.zone(all, Act::Wall, "");
        ui.d.fill(all, BLACK, 0.3 * v.clamp(0.0, 1.0), 0.0);
        let w = 400.0f32.min(self.w - 40.0);
        let lines = ui.wrap(&text, w - 48.0, 13.5, 400);
        let h = 132.0 + lines.len() as f32 * 20.0;
        let r = rect((self.w - w) / 2.0, (self.h - h) / 2.0 + (1.0 - v) * 24.0, w, h);
        ui.d.glass(&[Melt { r, round: 26.0, frost: 1.0, tint: th.panel }], PANEL, &th, Look { a: v.clamp(0.0, 1.0), ..Default::default() });
        ui.d.fade = smooth(0.3, 0.9, v);
        ui.d.fit(&title, r.x + 24.0, r.y + 34.0, w - 48.0, 18.0, 700, th.ink, 1.0);
        for (i, l) in lines.iter().enumerate() {
            ui.d.text(l, r.x + 24.0, r.y + 64.0 + i as f32 * 20.0, 13.5, 400, th.ink, 0.86);
        }
        let bw = (w - 58.0) / 2.0;
        for (i, (label, op)) in [(no, Op::CloseSheet), (yes, op)].into_iter().enumerate() {
            let b = rect(r.x + 24.0 + i as f32 * (bw + 10.0), r.bottom() - 62.0, bw, 40.0);
            let act = Act::Do(op);
            let (hv, k) = ui.feel(act);
            let k = mix(1.0, k, 0.3);
            let c = rect(b.x + b.w * (1.0 - k) / 2.0, b.y + b.h * (1.0 - k) / 2.0, b.w * k, b.h * k);
            let (bg, ink, a) = if i == 0 { (th.ink, th.ink, mix(th.f1, th.f2, hv)) } else if danger { (REC, WHITE, 1.0) } else { (th.accent, th.on, 1.0) };
            ui.d.fill(c, bg, a, 20.0);
            ui.d.text_at(label, b.x + bw / 2.0, b.y + 20.0, 14.0, 600, ink, 1.0, 0.5);
            ui.zone(b, act, "");
        }
        ui.d.fade = 1.0;
    }
    fn draw_tip(&mut self, ui: &mut Ui) {
        if !self.tip {
            return;
        }
        let Some((r, tip)) = ui.zone_at(ui.at.0, ui.at.1).map(|z| (z.r, z.tip)).filter(|z| !z.1.is_empty()) else { return };
        let th = ui.th;
        let w = ui.d.text.width(tip, 12.0, 500) + 24.0;
        let (x, y) = if r.right() < LEFT {
            (LEFT - 2.0, r.y + r.h / 2.0 - 14.0)
        } else {
            ((r.x + r.w / 2.0 - w / 2.0).clamp(8.0, (self.w - w - 8.0).max(8.0)), if r.bottom() + 40.0 < self.h { r.bottom() + 8.0 } else { r.y - 36.0 })
        };
        ui.d.glass(&[Melt { r: rect(x, y, w, 28.0), round: 14.0, frost: 1.0, tint: [th.panel[0], th.panel[1], th.panel[2], 0.78] }], CAP, &th, Look::default());
        ui.d.text_at(tip, x + w / 2.0, y + 14.0, 12.0, 500, th.ink, 1.0, 0.5);
    }

    /// The flask on its plate: a dark one in dark mode, a white one in light mode.
    fn draw_logo(&self, ui: &mut Ui, r: Rect) {
        let Some([white, black]) = self.logo else { return };
        let (dark, round, m) = (ui.th.dark, r.w * 0.23, r.w * 0.1);
        let c = mix(1.0, 0.11, dark);
        ui.d.soft(r.x, r.y + r.h * 0.04, r.w, r.h, [0.0; 3], 0.16, round, r.w * 0.12);
        ui.d.fill(r, [c, c, mix(1.0, 0.118, dark)], 1.0, round);
        ui.d.ring(r.x, r.y, r.w, r.h, ui.th.ink, 0.14, round, 1.0);
        for (l, a) in [(white, dark), (black, 1.0 - dark)] {
            if a > 0.0 {
                ui.d.photo(l.id, rect(r.x + m, r.y + m, r.w - 2.0 * m, r.h - 2.0 * m), [0.0, 0.0, 1.0, 1.0], 0.0, a);
            }
        }
    }

    /* ───────── overview ───────── */

    fn draw_home(&mut self, ui: &mut Ui) {
        let mut p = self.column(1020.0, 26.0);
        let th = ui.th;
        let r = p.row(58.0);
        squeeze(ui, "What are we making today?", r.x, r.y + 16.0, r.w, if self.phone() { 25.0 } else { 28.0 }, 700);
        ui.d.fit(if self.phone() { "Choose a tool. Add a file. Get it done." } else { "Drop a file. Choose a tool. Get it done." }, r.x, r.y + 45.0, r.w, 14.0, 400, th.ink, INK2);
        self.card(ui, &mut p, 16.0, 0.0, |a, ui, p| a.drop_area(ui, p, "Drop your files here", "Images · Videos", Icon::Inbox, "Choose files"));

        // four beside each other, or two over two where that is too narrow
        let cols = if p.w > 900.0 { 4 } else { 2 };
        let r = p.row(if cols == 4 { 148.0 } else { 312.0 });
        let w = (r.w - 16.0 * (cols - 1) as f32) / cols as f32;
        for (i, (name, what, icon, colours)) in [("QR Maker", "Link, WiFi or WhatsApp, with a logo", Icon::Qr, 2), ("Image Tools", "Convert, compress, resize & more", Icon::Photos, 4), ("Media Downloader", "Videos and sound from links", Icon::DownCircle, 3), ("Color Studio", "Codes, palettes and contrast", Icon::Palette, 5)].into_iter().enumerate() {
            let act = Act::Do(Op::Card(i as u8));
            let (hv, _) = ui.feel(act);
            let c = rect(r.x + (i % cols) as f32 * (w + 16.0), r.y + (i / cols) as f32 * 164.0 - 2.0 * hv, w, 148.0);
            pane(ui, c, 20.0);
            ui.d.ring(c.x, c.y, c.w, c.h, th.accent, 0.5 * hv, 20.0, 1.2);
            tile(ui, c.x + 20.0, c.y + 20.0, 46.0, icon, colours);
            ui.d.icon(Icon::Arrow, c.right() - 28.0, c.y + 42.0, 16.0, th.ink, mix(0.4, 1.0, hv));
            squeeze(ui, name, c.x + 20.0, c.y + 92.0, w - 34.0, 15.0, 600);
            let what = if w < 240.0 { ["Link, WiFi, chat", "Convert, resize…", "Video, photos…", "Codes, palettes"][i] } else { what };
            ui.d.fit(what, c.x + 20.0, c.y + 114.0, w - 36.0, 12.0, 400, th.ink, INK2);
            ui.zone(c, act, "");
        }

        if !self.recent.is_empty() {
            let list: Vec<(String, String, bool)> = self.recent.iter().map(|f| (files::name(f), f.parent().map_or(String::new(), files::name), files::is_video(f))).collect();
            self.card(ui, &mut p, 20.0, 2.0, |_, ui, p| {
                title(ui, p, "Recent files");
                p.near(10.0);
                for (i, (name, folder, video)) in list.iter().enumerate() {
                    let r = p.row(38.0);
                    let act = Act::Do(Op::Recent(i as u8));
                    let (hv, _) = ui.feel(act);
                    ui.d.fill(rect(r.x - 8.0, r.y, r.w + 16.0, r.h), th.ink, th.f1 * hv, 11.0);
                    ui.d.icon(if *video { Icon::Film } else { Icon::Photo }, r.x + 11.0, r.y + 19.0, 18.0, th.accent, 1.0);
                    let w = ui.d.text.width(folder, 11.5, 400).min(r.w * 0.3);
                    ui.d.fit(name, r.x + 32.0, r.y + 19.0, r.w - w - 50.0, 13.0, 500, th.ink, 1.0);
                    ui.d.fit(folder, r.right() - w, r.y + 19.0, w, 11.5, 400, th.ink, INK2);
                    ui.zone(rect(r.x - 8.0, r.y, r.w + 16.0, r.h), act, "");
                }
            });
        }
        signed(ui, &mut p, Icon::Lock, &format!("Your files stay on {HERE}."));
        self.finish(&p);
    }

    /* ───────── image tools ───────── */

    fn draw_hub(&mut self, ui: &mut Ui) {
        let th = ui.th;
        let mut p = self.column(1120.0, 22.0);
        heading(ui, &mut p, "Image Tools", "Convert, compress, resize — or turn your favourite moment into a GIF.");
        let any = !self.items.is_empty();
        steps(ui, &mut p, any as usize, ["Add files", "Choose a tool", "Save your result"]);
        if !any {
            self.card(ui, &mut p, 16.0, 0.0, |a, ui, p| a.drop_area(ui, p, "Drop images or a video here", "Images for your tools · A video opens Video to GIF", Icon::PhotoPlus, "Choose files"));
        } else {
            self.card(ui, &mut p, 18.0, 14.0, |a, ui, p| {
                let n = a.items.len();
                let it = a.big.as_ref().and_then(|b| a.items.iter().find(|i| i.id == b.id)).or(a.items.first()).map(|i| (i.id, files::name(&i.path), i.w, i.h, i.bytes, i.tex, i.bad.clone()));
                let Some((id, name, w, h, bytes, tex, bad)) = it else { return };
                let r = p.row(34.0);
                icon_button(ui, r.right() - 15.0, r.y + 17.0, Icon::Close, 14.0, if n > 1 { Act::Do(Op::Clear) } else { Act::Do(Op::Remove(id)) }, 0.8, if n > 1 { "Remove all" } else { "Remove" });
                icon_button(ui, r.right() - 49.0, r.y + 17.0, Icon::Plus, 17.0, Act::Do(Op::Add), 0.9, "Add more files");
                ui.d.fit(&name, r.x, r.y + 8.0, r.w - 80.0, 14.0, 600, th.ink, 1.0);
                let s = if w > 0 { format!("{w} × {h} · {}", files::size(bytes)) } else { files::size(bytes) };
                ui.d.text(&if n > 1 { format!("{s} · {n} files selected") } else { s }, r.x, r.y + 26.0, 11.5, 400, th.ink, INK2);
                let r = p.row(230.0);
                let big = a.big.as_ref().filter(|b| b.id == id).and_then(|b| b.before).or(tex);
                crate::tools::frame(ui, r, big, bad.as_deref(), a.now);
                a.pills(ui, p);
            });
        }

        let r = p.row(36.0);
        let chip_w = soft_w(ui, true, "Favorites");
        chip(ui, rect(r.right() - chip_w, r.y + 3.0, chip_w, 30.0), Some(if self.stars_only { Icon::Starred } else { Icon::Star }), "Favorites", Act::Do(Op::Stars), "Only the tools with a star", self.stars_only);
        self.search(ui, rect(r.x, r.y, (r.w - chip_w - 12.0).min(420.0), 36.0), Key::Find, "Find a tool…");

        let found = self.found();
        let r = p.row(20.0);
        ui.d.text(if any { "Choose your next step" } else { "Choose a tool" }, r.x, r.y + 10.0, 15.0, 600, th.ink, 1.0);
        ui.d.num(&plural(found.len(), "tool"), r.right(), r.y + 10.0, 12.0, 400, th.ink, INK2, 1.0);
        p.near(14.0);
        let cols = ((p.w + 14.0) / 194.0).floor().max(2.0);
        let (w, h) = ((p.w + 14.0) / cols - 14.0, 138.0);
        let all = p.row(((found.len() as f32 / cols).ceil() * (h + 14.0) - 14.0).max(60.0));
        for (i, t) in found.iter().enumerate() {
            let act = Act::Do(Op::Open(*t));
            let star = Act::Do(Op::Star(*t));
            let (hv, k) = ui.feel(act);
            let hs = ui.feel(star).0;
            let hv = hv.max(hs);
            let c = rect(all.x + (i as f32 % cols) * (w + 14.0), all.y + (i as f32 / cols).floor() * (h + 14.0) - 2.0 * hv, w, h);
            pane(ui, c, 18.0);
            ui.d.ring(c.x, c.y, w, h, th.accent, 0.55 * hv, 18.0, 1.2);
            let a = t.about();
            let s = 54.0 * mix(1.0, k, 0.5);
            tile(ui, c.x + (w - s) / 2.0, c.y + 24.0 + (54.0 - s) / 2.0, s, a.icon, a.tile);
            let name = ui.d.short(a.name, w - 16.0, 13.0, 600).into_owned();
            ui.d.text_at(&name, c.x + w / 2.0, c.y + 104.0, 13.0, 600, th.ink, 1.0, 0.5);
            ui.zone(c, act, a.what);
            let on = self.set.stars.contains(t);
            let (x, y) = (c.right() - 20.0, c.y + 20.0);
            ui.d.icon(if on { Icon::Starred } else { Icon::Star }, x, y, 15.0, if on { th.busy } else { th.ink }, if on { 1.0 } else { hv * mix(0.55, 1.0, hs) });
            ui.zone(rect(x - 14.0, y - 14.0, 28.0, 28.0), star, if on { "Remove from Favorites" } else { "Add to Favorites" });
        }
        if found.is_empty() {
            let s = if self.stars_only { "No favorites yet. Point at a tool and press its star." } else { "No tool matches. Try “photo” or “video”." };
            ui.d.text_at(s, all.x + all.w / 2.0, all.y + 30.0, 13.0, 400, th.ink, INK2, 0.5);
        }
        signed(ui, &mut p, Icon::Lock, &format!("Your files stay on {HERE}."));
        self.finish(&p);
    }
    fn search(&mut self, ui: &mut Ui, r: Rect, k: Key, hint: &str) {
        let th = ui.th;
        let key = (0, k);
        let on = self.typing == Some(key);
        ui.d.fill(r, if th.dark > 0.5 { BLACK } else { WHITE }, mix(0.5, 0.22, th.dark), r.h / 2.0);
        ui.d.ring(r.x, r.y, r.w, r.h, if on { th.accent } else { th.ink }, if on { 1.0 } else { 0.14 }, r.h / 2.0, if on { 1.6 } else { 1.0 });
        ui.d.icon(Icon::Find, r.x + 20.0, r.y + r.h / 2.0, 16.0, th.ink, INK2);
        let mut f = self.fields.remove(&key).unwrap_or_default();
        let full = !f.text.is_empty();
        ui.zone(r, Act::Type(0, k), "");
        ui.field(&mut f, rect(r.x + 38.0, r.y, r.w - if full { 74.0 } else { 52.0 }, r.h), 13.0, 400, on, hint, 1.0);
        self.fields.insert(key, f);
        if full {
            icon_button(ui, r.right() - 19.0, r.y + r.h / 2.0, Icon::Close, 12.0, Act::Do(Op::ClearFind), 0.8, "Clear");
        }
    }

    /* ───────── history ───────── */

    fn draw_history(&mut self, ui: &mut Ui) {
        let th = ui.th;
        let mut p = self.column(980.0, 20.0);
        heading(ui, &mut p, "History", "Everything you made, and where it went.");
        self.card(ui, &mut p, 16.0, 0.0, |a, ui, p| {
            let r = p.row(36.0);
            let x = a.popup(ui, r.right(), r.y + 18.0, 180.0, 0, Key::Filter, &[(0, "All results"), (1, "Saved"), (2, "Needs attention")]);
            a.search(ui, rect(r.x, r.y, x - r.x - 12.0, 36.0), Key::Hist, if p.slim() { "Search…" } else { "Search files and tools…" });
        });
        let q = self.fields.get(&(0, Key::Hist)).map_or(String::new(), |f| f.text.trim().to_lowercase());
        let list: Vec<usize> = self.history.iter().enumerate().filter(|(_, e)| match self.filter { 1 => e.to.is_some(), 2 => e.to.is_none(), _ => true }).filter(|(_, e)| q.is_empty() || [e.tool.as_str(), &e.from, &e.note].iter().any(|s| s.to_lowercase().contains(&q)) || e.to.as_ref().is_some_and(|p| files::name(p).to_lowercase().contains(&q))).map(|(i, _)| i).collect();
        if !self.history.is_empty() {
            let r = p.row(30.0);
            ui.d.text(&plural(list.len(), "record"), r.x + 2.0, r.y + 15.0, 12.5, 400, th.ink, INK2);
            let x = soft_right(ui, r.right(), r.y + 15.0, None, "Clear History", Act::Do(Op::AskClearHistory), "Only the list; your files stay");
            soft_right(ui, x, r.y + 15.0, None, "Export Report", Act::Do(Op::Report), "Save this list as a table");
        }
        p.near(12.0);
        if list.is_empty() {
            let r = p.row(220.0);
            let (cx, cy) = r.mid();
            ui.d.icon(Icon::History, cx, cy - 34.0, 46.0, th.ink, INK3);
            let none = self.history.is_empty();
            ui.d.text_at(if none { "Nothing here yet" } else { "No record matches" }, cx, cy + 12.0, 16.0, 600, th.ink, 1.0, 0.5);
            ui.d.text_at(if none { "Files you make are listed here, and nowhere else." } else { "Try another word or another filter." }, cx, cy + 36.0, 12.5, 400, th.ink, INK2, 0.5);
        }
        let h = 64.0;
        let all = p.row((list.len() as f32 * (h + 8.0) - 8.0).max(0.0));
        for (n, i) in list.into_iter().enumerate() {
            let c = rect(all.x, all.y + n as f32 * (h + 8.0), all.w, h);
            if c.y > self.h || c.bottom() < 0.0 {
                continue;
            }
            let e = &self.history[i];
            pane(ui, c, 16.0);
            let (cy, good) = (c.y + h / 2.0, e.to.is_some());
            if good { tick(ui, c.x + 28.0, cy, 20.0, true, th.good) } else { ui.d.icon(Icon::Alert, c.x + 28.0, cy, 21.0, th.bad(), 1.0) }
            let mut right = c.right() - 12.0;
            icon_button(ui, right - 15.0, cy, Icon::Bin, 15.0, Act::Do(Op::Forget(i as u32)), 0.7, "Take off the list; the file stays");
            right -= 38.0;
            if e.path.is_some() || e.tool.starts_with(Tool::Download.name()) {
                icon_button(ui, right - 15.0, cy, Icon::Again, 15.0, Act::Do(Op::Reopen(i as u32)), 0.8, "Open the original in the tool again");
                right -= 38.0;
            }
            if good {
                right = soft_right(ui, right, cy, None, "Show", Act::Do(Op::Show(i as u32)), SHOW);
            }
            let size = if e.after == 0 { String::new() } else if e.before > e.after { format!("{} → {}", files::size(e.before), files::size(e.after)) } else { files::size(e.after) };
            let w = ui.d.num(&ago(e.when), right - 6.0, cy - 9.0, 11.5, 400, th.ink, INK2, 1.0).max(ui.d.num(&size, right - 6.0, cy + 9.0, 11.5, 400, th.ink, INK2, 1.0));
            let (x, max) = (c.x + 52.0, right - w - c.x - 74.0);
            ui.d.fit(&e.tool, x, cy - 10.0, max, 13.5, 600, th.ink, 1.0);
            let s = e.to.as_ref().map_or(format!("{} · {}", e.from, e.note), |p| files::name(p));
            ui.d.fit(&s, x, cy + 10.0, max, 12.0, 400, if good { th.ink } else { th.bad() }, if good { INK2 } else { 1.0 });
        }
        self.finish(&p);
    }

    /* ───────── settings ───────── */

    fn draw_settings(&mut self, ui: &mut Ui) {
        let mut p = self.column(760.0, 20.0);
        heading(ui, &mut p, "Settings", "Make WizLab yours.");
        self.card(ui, &mut p, 24.0, 16.0, |a, ui, p| {
            let th = ui.th;
            title(ui, p, "Appearance");
            let r = p.row(112.0);
            let w = ((r.w - 28.0) / 3.0).min(190.0);
            let now = match a.set.look { Mode::Light => 0, Mode::Dark => 1, Mode::System => 2 };
            for (i, (name, icon)) in [("Light", Icon::Sun), ("Dark", Icon::Moon), ("System", Icon::Desktop)].into_iter().enumerate() {
                let c = rect(r.x + i as f32 * (w + 14.0), r.y, w, 84.0);
                let act = Act::Do(Op::Look(i as u8));
                let (hv, _) = ui.feel(act);
                // a small window in that look; the system's is half of each
                for (part, dark) in [(0.0, i == 1), (0.5, i != 0)] {
                    let (bg, ink, pane) = if dark { (hex(0x1b1e25), WHITE, hex(0x343944)) } else { (hex(0xe4e8f1), BLACK, WHITE) };
                    ui.d.clip(rect(c.x + c.w * part, c.y, c.w / 2.0, c.h), 0.0, 0.0);
                    ui.d.fill(c, bg, 1.0, 14.0);
                    ui.d.fill(rect(c.x + 8.0, c.y + 8.0, 16.0, c.h - 16.0), pane, 1.0, 6.0);
                    ui.d.fill(rect(c.x + 30.0, c.y + 8.0, c.w - 38.0, 12.0), pane, 1.0, 6.0);
                    ui.d.fill(rect(c.x + 30.0, c.y + 26.0, c.w - 38.0, c.h - 34.0), pane, 1.0, 8.0);
                    ui.d.fill(rect(c.x + 40.0, c.y + 36.0, c.w - 78.0, 5.0), ink, 0.35, 2.5);
                    ui.d.fill(rect(c.x + 40.0, c.y + 47.0, c.w * 0.3, 5.0), ink, 0.18, 2.5);
                    ui.d.unclip();
                }
                let on = now == i;
                ui.d.ring(c.x - 3.0, c.y - 3.0, c.w + 6.0, c.h + 6.0, if on { th.accent } else { th.ink }, if on { 1.0 } else { mix(0.0, 0.25, hv) }, 17.0, 2.0);
                let tw = ui.d.text.width(name, 12.5, 500);
                let x = c.x + (c.w - tw - 20.0) / 2.0;
                ui.d.icon(icon, x + 7.0, c.bottom() + 20.0, 15.0, if on { th.accent } else { th.ink }, if on { 1.0 } else { 0.75 });
                ui.d.text(name, x + 20.0, c.bottom() + 20.0, 12.5, if on { 600 } else { 500 }, th.ink, 1.0);
                ui.zone(rect(c.x, c.y, c.w, 112.0), act, "");
            }
            line(ui, p);
            title(ui, p, "Choose your accent");
            let r = p.row(62.0);
            for (i, (name, light, dark)) in ACCENTS.iter().enumerate() {
                let (x, y) = (r.x + 30.0 + i as f32 * ((r.w - 54.0) / 5.0).min(76.0), r.y + 20.0);
                let act = Act::Do(Op::Accent(i as u8));
                let (hv, k) = ui.feel(act);
                let on = a.set.accent as usize == i;
                let c = blend(*light, *dark, th.dark);
                ui.d.dot(x, y, (32.0 + 2.0 * hv) * k, c, 1.0);
                if on {
                    ui.d.ring(x - 20.0, y - 20.0, 40.0, 40.0, c, 1.0, 20.0, 2.0);
                    ui.d.icon(Icon::Check, x, y, 16.0, th.on, 1.0);
                }
                ui.d.text_at(name, x, y + 33.0, 11.5, if on { 600 } else { 400 }, th.ink, if on { 1.0 } else { INK2 }, 0.5);
                ui.zone(rect(x - 24.0, y - 20.0, 48.0, 62.0), act, "");
            }
            small(ui, p, "Accents become brighter in Dark mode and deeper in Light mode.");
        });
        self.card(ui, &mut p, 24.0, 16.0, |a, ui, p| {
            title(ui, p, "Output Settings");
            a.save_to(ui, p);
            a.entry(ui, p, "Filename suffix", 0, Key::Suffix, "Nothing", "");
            small(ui, p, "WizLab always makes new files. A number is added when an output filename already exists.");
        });
        self.card(ui, &mut p, 24.0, 14.0, |a, ui, p| {
            title(ui, p, "Updates");
            a.toggle(ui, p, 0, Key::Updates, "Look for new versions once a day");
            let r = p.row(30.0);
            let s = if a.installing.is_some() { "The update is on its way…" } else { "Check for Updates" };
            let w = soft_w(ui, true, s);
            soft(ui, r.x, r.y + 15.0, w, Some(Icon::Again), s, Act::Do(Op::CheckUpdate), "");
            small(ui, p, "Only the list of versions is read from GitHub. Nothing about you or your files is sent, and a new WizLab is installed only when you agree.");
        });
        self.card(ui, &mut p, 24.0, 12.0, |a, ui, p| {
            let th = ui.th;
            title(ui, p, "Helpers");
            for (on, name, what) in [(a.helpers.0, "ffmpeg", "for videos and GIFs"), (a.helpers.1, "yt-dlp", "for downloads")] {
                let r = p.row(24.0);
                if on { tick(ui, r.x + 9.0, r.y + 12.0, 17.0, true, th.good) } else { ui.d.icon(Icon::Alert, r.x + 9.0, r.y + 12.0, 18.0, th.bad(), 1.0) }
                let w = ui.d.text(name, r.x + 27.0, r.y + 12.0, 13.0, 600, th.ink, 1.0);
                ui.d.text(what, r.x + 35.0 + w, r.y + 12.0, 12.5, 400, th.ink, INK2);
                let wait = name == "yt-dlp" && a.renewing;
                ui.d.text_at(if wait { "Updating…" } else if on { "Ready" } else { "Not found" }, r.right(), r.y + 12.0, 12.5, 500, if wait { th.ink } else if on { th.good } else { th.bad() }, 1.0, 1.0);
            }
            if !a.helpers.0 && cfg!(target_os = "macos") {
                small(ui, p, "Install ffmpeg in Terminal with: brew install ffmpeg");
            }
            small(ui, p, if a.set.updates { "Sites change often, so yt-dlp is brought up to date by itself, once a day." } else { "yt-dlp is not brought up to date while “Look for new versions” is off." });
        });
        self.card(ui, &mut p, 24.0, 0.0, |a, ui, p| {
            let th = ui.th;
            let r = p.row(60.0);
            a.draw_logo(ui, rect(r.x, r.y, 60.0, 60.0));
            ui.d.text("WizLab", r.x + 78.0, r.y + 19.0, 18.0, 700, th.ink, 1.0);
            ui.d.text(concat!("Version ", env!("CARGO_PKG_VERSION"), " · by Adzim"), r.x + 78.0, r.y + 42.0, 12.5, 400, th.ink, INK2);
        });
        self.finish(&p);
    }
}
