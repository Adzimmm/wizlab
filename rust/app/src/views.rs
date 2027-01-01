//! What lies under the glass, and the glass around it: the lanes of tools, pictures, videos, downloads, history and settings.

use crate::app::*;
use crate::gfx::*;
use crate::panel::{Pen, seen};
use crate::store::now;
use crate::ui::*;
use std::path::Path;
use std::sync::atomic::Ordering::Relaxed;
use wizlab_engine::files;
use wizlab_engine::video::LONGEST;

const LANE: f32 = 58.0;
const LINE: f32 = 32.0;
const PANEL_W: f32 = 300.0;

/// The largest box of this shape inside another, in the middle.
fn inside(r: Rect, w: f32, h: f32) -> Rect {
    let k = (r.w / w.max(1.0)).min(r.h / h.max(1.0));
    let (w, h) = (w * k, h * k);
    rect(r.x + (r.w - w) / 2.0, r.y + (r.h - h) / 2.0, w, h)
}
fn clock(t: f64) -> String {
    format!("{}:{:04.1}", (t / 60.0) as u64, t % 60.0)
}
fn plural(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}
fn less(before: u64, after: u64) -> String {
    if before == 0 || after == 0 {
        return String::new();
    }
    let p = (after as f64 / before as f64 - 1.0) * 100.0;
    if p.abs() < 0.5 { String::new() } else { format!("{}{:.0}%", if p < 0.0 { "−" } else { "+" }, if p < 0.0 { p.abs().min(99.0) } else { p }) }
}
fn ago(t: u64) -> String {
    match now().saturating_sub(t) {
        0..60 => "Just now".into(),
        s @ 60..3600 => format!("{} min ago", s / 60),
        s @ 3600..86400 => format!("{} h ago", s / 3600),
        s => plural((s / 86400) as usize, "day") + " ago",
    }
}

impl App {
    fn layout(&mut self) {
        let m = 12.0;
        let sv = self.mo.side.v.clamp(0.0, 1.0);
        let closed = rect(if self.lights { 98.0 } else { m }, m, 40.0, 40.0);
        let side = rect(m, m, 224.0, self.h - 2.0 * m);
        let open = rect(side.right() - 46.0, m, 40.0, 40.0);
        let title = mix(closed.right() + 14.0, side.right() + 16.0, sv);
        let acts = rect(self.w - m - 120.0, m, 120.0, 40.0);
        let tw = if self.w - title > 760.0 { 318.0 } else { 132.0 };
        let tabs = rect(((title + self.w) / 2.0 - tw / 2.0).min(acts.x - 10.0 - tw), m, tw, 40.0);
        let pv = self.mo.panel.v;
        let panel = rect(mix(self.w + 40.0, self.w - m - PANEL_W, pv), 64.0, PANEL_W, self.h - 64.0 - m);
        let left = mix(20.0, side.right() + 16.0, sv);
        let right = if matches!(self.view, View::Tool(_)) { self.w - m - PANEL_W - 16.0 } else { self.w - 20.0 };
        let page = rect(left, 64.0, right - left, self.h - 64.0);
        let dw = page.w.min(480.0);
        let dock = rect(page.x + (page.w - dw) / 2.0, mix(self.h + 30.0, self.h - m - 56.0, self.mo.dock.v), dw, 56.0);
        self.g = Geo { side, side_b: closed.to(open, sv), tabs, acts, panel, dock, page, title };
    }

    pub fn compose(&mut self, ui: &mut Ui) {
        ui.th = Theme::at(self.mo.dark.v.clamp(0.0, 1.0), self.sys_solid);
        self.layout();
        ui.zones.clear();
        ui.d.begin(self.w, self.h);
        ui.d.boot = 1.0;
        ui.zone(rect(0.0, 0.0, self.w, self.h), Act::Page, "");
        ui.zone(rect(0.0, 0.0, self.w, 60.0), Act::Bar, "");

        // what the glass bends
        ui.d.fade = mix(0.0, 1.0, self.mo.page.v.clamp(0.0, 1.0));
        self.draw_glow(ui);
        match self.view {
            View::Home => self.draw_home(ui),
            View::Tool(Tool::Download) => self.draw_links(ui),
            View::Tool(Tool::Qr) => self.draw_qr(ui),
            View::Tool(_) if self.big.is_some() => self.draw_big(ui),
            View::Tool(t) => self.draw_grid(ui, t),
            View::History => self.draw_history(ui),
            View::Settings => self.draw_settings(ui),
        }
        ui.d.fade = 1.0;
        // pictures melt away under the title
        let th = ui.th;
        ui.d.b(0.0, 0.0, self.w, 30.0, th.bg, 0.94, 0.0);
        ui.d.fade(0.0, 30.0, self.w, 38.0, th.bg, 0.94, 0.0, true);

        ui.d.stage();
        self.draw_title(ui);
        self.draw_side(ui);
        self.draw_tabs(ui);
        self.draw_acts(ui);
        if self.mo.panel.v > 0.01 {
            ui.d.glass(&[Melt { r: self.g.panel, round: 22.0, frost: 1.0, tint: th.panel }], PANEL, &th, Look::default());
            self.draw_panel(ui);
        }
        if self.mo.dock.v > 0.01 {
            self.draw_dock(ui);
        }

        ui.d.stage();
        // the drop that runs along the tabs
        let d = self.mo.tab.d.abs();
        if d > 0.02 && !matches!(self.view, View::Tool(_)) {
            let (t, a) = (self.g.tabs, (d * 0.6).min(1.0));
            let sw = (t.w - 8.0) / 3.0;
            let r = rect(t.x + 4.0 + self.mo.tab.v * sw, t.y + 1.0, sw, t.h - 2.0).grow(a * 3.0);
            ui.d.glass(&[Melt { r, round: r.h / 2.0, frost: 0.0, tint: th.clear }], LENS, &th, Look { a, mag: 0.1, ..Default::default() });
        }
        self.draw_toast(ui);
        self.draw_drop(ui);
        self.draw_sheet(ui);
        self.draw_tip(ui);
        ui.d.end();
    }

    /// The colour of the open tool, far behind everything.
    fn draw_glow(&mut self, ui: &mut Ui) {
        let View::Tool(t) = self.view else { return };
        let (c, a) = (t.hue(), mix(0.16, 0.24, ui.th.dark));
        for (x, y, s) in [(-120.0, self.h * 0.5, 460.0), (self.w - 300.0, -80.0, 480.0), (self.w * 0.5, self.h - 110.0, 320.0), (self.w - 260.0, self.h - 300.0, 420.0)] {
            ui.d.soft(x, y, s, s, c, a, s / 2.0, s * 0.42);
        }
    }

    /* ───────── around ───────── */

    fn draw_title(&mut self, ui: &mut Ui) {
        let th = ui.th;
        let (mut x, mut max) = (self.g.title, self.g.tabs.x - self.g.title - 14.0);
        if max < 50.0 {
            return;
        }
        let (one, two) = match self.view {
            View::Home => ("WizLab".to_string(), "Everything stays on this computer".to_string()),
            View::History => ("History".into(), plural(self.history.len(), "file")),
            View::Settings => ("Settings".into(), format!("WizLab {}", env!("CARGO_PKG_VERSION"))),
            View::Tool(t) => (t.name().into(), t.about().1.into()),
        };
        if matches!(self.view, View::Tool(_)) {
            ui.button(rect(x - 8.0, 14.0, 36.0, 36.0), Icon::Left, 18.0, Act::Do(Op::Home), false, 1.0, "All tools");
            (x, max) = (x + 32.0, max - 32.0);
        } else if self.logo.is_some() {
            self.draw_logo(ui, rect(x - 4.0, 11.0, 42.0, 42.0));
            (x, max) = (x + 44.0, max - 44.0);
        }
        ui.d.fit(&one, x, 24.2, max, 17.0, 700, th.ink, 1.0);
        ui.d.fit(&two, x, 41.8, max, 12.0, 400, th.ink, INK2);
    }

    fn draw_side(&mut self, ui: &mut Ui) {
        let th = ui.th;
        let sv = self.mo.side.v.max(0.0);
        let s1 = sv.min(1.0);
        let m = Melt { r: self.g.side_b.to(self.g.side, sv), round: mix(20.0, 22.0, sv), frost: mix(0.8, 1.0, s1), tint: std::array::from_fn(|i| mix(th.plate[i], th.panel[i], s1)) };
        ui.d.glass(&[m], if sv > 0.5 { PANEL } else { PILL }, &th, Look::default());
        if sv > 0.4 {
            let r = self.g.side;
            ui.zone(r, Act::List, "");
            ui.zone(rect(r.x, r.y, r.w, 44.0), Act::Bar, "");
            ui.d.fade = smooth(0.55, 0.98, sv);
            let q = rect(r.x + 10.0, r.y + 52.0, r.w - 20.0, 34.0);
            let key = (0, Key::Find);
            let on = self.typing == Some(key);
            ui.d.fill(q, th.ink, if on { th.f2 } else { th.f1 }, 17.0);
            ui.d.icon(Icon::Find, q.x + 18.0, q.y + 17.0, 16.0, th.ink, INK2);
            let mut f = self.fields.remove(&key).unwrap_or_default();
            let full = !f.text.is_empty();
            ui.zone(q, Act::Type(0, Key::Find), "");
            ui.field(&mut f, rect(q.x + 34.0, q.y, q.w - 34.0 - if full { 30.0 } else { 12.0 }, q.h), 13.0, 400, on, "Search tools", 1.0);
            self.fields.insert(key, f);
            if full {
                ui.button(rect(q.right() - 30.0, q.y + 4.0, 26.0, 26.0), Icon::Close, 13.0, Act::Do(Op::ClearFind), false, 0.8, "Clear");
            }
            self.draw_list(ui, rect(r.x + 10.0, r.y + 94.0, r.w - 20.0, r.h - 104.0));
            ui.d.fade = 1.0;
        }
        ui.button(self.g.side_b, Icon::Side, 20.0, Act::Do(Op::Side), false, 1.0, "Tools");
    }
    fn draw_list(&mut self, ui: &mut Ui, r: Rect) {
        let th = ui.th;
        let found = self.found();
        let all = self.fields.get(&(0, Key::Find)).is_none_or(|f| f.text.trim().is_empty());
        ui.d.clip(r, 28.0, 0.0);
        let mut y = r.y - self.scroll[0];
        let mut groups: Vec<(&str, Vec<Tool>)> = vec![];
        if all && !self.set.stars.is_empty() {
            groups.push(("Favourites", self.set.stars.clone()));
        }
        groups.extend(GROUPS.iter().map(|g| (g.0, g.1.iter().copied().filter(|t| found.contains(t)).collect())));
        // a tool that is twice in the list is pressed where it was drawn last
        for (name, list) in groups.into_iter().filter(|g| !g.1.is_empty()) {
            ui.d.text(name, r.x + 10.0, y + 17.8, 12.0, 600, th.ink, INK2);
            y += 30.0;
            for t in list {
                let line = rect(r.x, y, r.w, LINE);
                if line.bottom() > r.y && line.y < r.bottom() {
                    let act = Act::Do(Op::Open(t));
                    let (hv, k) = ui.feel(act);
                    let on = self.view == View::Tool(t);
                    ui.d.fill(line, th.ink, if on { th.f2 } else { th.f1 * hv }, 10.0);
                    ui.d.dot(r.x + 14.5, y + 16.0, 9.0 * (1.0 + (1.0 - k) * 5.0), t.hue(), 1.0);
                    ui.d.fit(t.name(), r.x + 29.0, y + 16.0, r.w - 56.0, 13.0, if on { 600 } else { 400 }, th.ink, 1.0);
                    seen(ui, line, r, act, "");
                    if t == Tool::Recipes && self.set.watching {
                        // it works by itself now
                        ui.d.dot(r.right() - 14.0, y + 16.0, 7.0, Tool::Crop.hue(), 1.0);
                    }
                }
                y += LINE;
            }
        }
        if found.is_empty() {
            for s in ["No tool has that name.", "Try “photo” or “video”."] {
                ui.d.text(s, r.x + 10.0, y + 18.0, 13.0, 400, th.ink, INK2);
                y += 18.0;
            }
        }
        ui.d.unclip();
        self.most[0] = (y + self.scroll[0] - r.y + 20.0 - r.h).max(0.0);
        self.scroll[0] = self.scroll[0].clamp(0.0, self.most[0]);
    }

    fn draw_tabs(&mut self, ui: &mut Ui) {
        let th = ui.th;
        let r = self.g.tabs;
        ui.d.glass(&[Melt::pill(r, &th)], PILL, &th, Look::default());
        ui.zone(r, Act::Wall, "");
        let sw = (r.w - 8.0) / 3.0;
        let words = sw > 80.0;
        ui.d.b(r.x + 4.0 + self.mo.tab.v * sw, r.y + 4.0, sw, r.h - 8.0, th.ink, th.pill, 16.0);
        for (i, (ic, name, op)) in [(Icon::Home, "Tools", Op::Home), (Icon::Clock, "History", Op::History), (Icon::Gear, "Settings", Op::Settings)].into_iter().enumerate() {
            let b = rect(r.x + 4.0 + i as f32 * sw, r.y, sw, r.h);
            let (cx, cy) = b.mid();
            let (hv, k) = ui.feel(Act::Do(op));
            let a = mix(0.74, 1.0, (1.0 - (self.mo.tab.v - i as f32).abs().min(1.0)).max(hv));
            if words {
                let tw = ui.d.text.width(name, 13.0, 600);
                let x = cx - (tw + 24.0) / 2.0;
                ui.d.icon_k(ic, x + 9.0, cy, 18.0, k, th.ink, a);
                ui.d.text(name, x + 24.0, cy, 13.0, 600, th.ink, a);
            } else {
                ui.d.icon_k(ic, cx, cy, 19.0, k, th.ink, a);
            }
            ui.zone(b, Act::Do(op), if words { "" } else { name });
        }
    }
    fn draw_acts(&mut self, ui: &mut Ui) {
        let th = ui.th;
        let r = self.g.acts;
        ui.d.glass(&[Melt::pill(r, &th)], PILL, &th, Look::default());
        ui.zone(r, Act::Wall, "");
        let at = |i: f32| rect(r.right() - 40.0 * (i + 1.0), r.y, 40.0, 40.0);
        ui.button(at(2.0), Icon::Plus, 20.0, Act::Do(Op::Add), false, 1.0, "Add files");
        ui.button(at(1.0), Icon::Paste, 19.0, Act::Do(Op::Paste), false, 1.0, "Paste a picture or links");
        ui.button(at(0.0), Icon::Theme, 20.0, Act::Do(Op::FlipLook), false, 1.0, "Light or dark");
    }

    fn draw_dock(&mut self, ui: &mut Ui) {
        let th = ui.th;
        let r = self.g.dock;
        ui.d.glass(&[Melt { r, round: 28.0, frost: 0.8, tint: th.plate }], PANEL, &th, Look { sh: 0.9, ..Default::default() });
        ui.zone(r, Act::Wall, "");
        let cy = r.y + 28.0;
        let tool = self.batch.as_ref().map_or(self.tool, |b| b.tool);
        let busy = self.batch.is_some();
        let stopping = self.batch.as_ref().is_some_and(|b| b.halt.load(Relaxed));
        let (count, bytes) = if self.tool == Tool::Download {
            (self.links.iter().filter(|l| !matches!(l.state, State::Done(..))).count(), 0)
        } else {
            (self.shown().count(), self.shown().map(|i| i.bytes).sum::<u64>())
        };
        let ready = busy || match self.tool { Tool::Qr => self.qr.is_some(), Tool::Download => count > 0 || self.fields.get(&(0, Key::Links)).is_some_and(|f| !f.text.is_empty()), _ => count > 0 };

        // the white button
        let act = Act::Do(Op::Run);
        let (hv, k) = ui.feel(act);
        let label = if busy { "Stop" } else { tool.about().4 };
        let w = ui.d.text.width(label, 14.0, 700) + 52.0;
        let k = mix(1.0, k, 0.4) * (1.0 + 0.02 * hv);
        let b = rect(r.x + 7.0, cy - 21.0, w, 42.0);
        let (bx, by) = b.mid();
        ui.d.b(bx - w * k / 2.0, by - 21.0 * k, w * k, 42.0 * k, th.ink, if ready { 1.0 } else { 0.35 }, 21.0 * k);
        ui.d.icon_k(if busy { Icon::Stop } else { Icon::Play }, b.x + 22.0, cy, 18.0, k, th.bg, 1.0);
        ui.d.text(label, b.x + 36.0, cy, 14.0, 700, th.bg, 1.0);
        ui.zone(b, act, if cfg!(target_os = "macos") { "⌘R" } else { "Ctrl+R" });

        let right = r.right() - 8.0;
        let at = |i: f32| rect(right - 40.0 * (i + 1.0), cy - 20.0, 40.0, 40.0);
        let has_list = self.tool != Tool::Qr;
        if has_list {
            ui.button(at(0.0), Icon::Bin, 18.0, Act::Do(Op::Clear), false, if count > 0 && !busy { 0.95 } else { 0.35 }, "Clear the list");
        }
        let n = has_list as u8 as f32;
        let where_ = files::name(&self.set.folder);
        let fw = (ui.d.text.width(&where_, 12.0, 600) + 40.0).min(128.0);
        let f = rect(right - 40.0 * n - fw - 2.0, cy - 15.0, fw, 30.0);
        let act = Act::Do(Op::Folder);
        let (hv, kk) = ui.feel(act);
        ui.d.fill(f, th.ink, mix(th.f1, th.f2, hv), 15.0);
        ui.d.icon_k(Icon::Folder, f.x + 16.0, cy, 15.0, kk, th.ink, 0.95);
        ui.d.fit(&where_, f.x + 28.0, cy, fw - 38.0, 12.0, 600, th.ink, 1.0);
        ui.zone(f, act, "Where new files go");

        let x = b.right() + 15.0;
        let max = f.x - x - 10.0;
        let (one, two, link) = if let Some(b) = &self.batch {
            (format!("{} of {}", (b.done + 1).min(b.total), b.total), if stopping { "Stopping…".into() } else { format!("{}…", b.tool.name()) }, false)
        } else if let Some((_, s, p)) = self.over.as_ref().filter(|o| o.0 == self.tool && !o.1.is_empty()) {
            (s.clone(), if p.is_some() { "Show in folder".to_string() } else { String::new() }, p.is_some())
        } else if self.tool == Tool::Qr {
            (if self.qr.is_some() { "Ready".into() } else { "QR code".into() }, if self.qr.is_some() { "PNG, 1200 px".into() } else { "Type on the right".to_string() }, false)
        } else if self.tool == Tool::Download {
            (if count == 0 { "No links yet".into() } else { plural(count, "link") }, self.set.how.kind.name().to_string(), false)
        } else if count == 0 {
            (if self.tool.takes(false) { "No photos yet" } else { "No videos yet" }.to_string(), "Drop or add some".into(), false)
        } else {
            (plural(count, if self.shown().any(|i| !i.video) { if self.shown().any(|i| i.video) { "file" } else { "photo" } } else if self.tool.takes(false) { "photo" } else { "video" }), files::size(bytes), false)
        };
        if max > 30.0 {
            let size = if ui.d.text.width(&one, 17.0, 600) > max { 13.0 } else { 17.0 };
            ui.d.fit(&one, x, r.y + 21.0, max, size, 600, th.ink, 1.0);
            let (hv, _) = ui.feel(Act::Do(Op::Reveal));
            let c = if link { blend(th.ink, tool.hue(), 0.55 * th.dark + 0.1) } else { th.ink };
            ui.d.fit(&two, x, r.y + 38.0, max, 11.5, if link { 600 } else { 400 }, c, if link { mix(0.9, 1.0, hv) } else { INK2 });
            if link {
                ui.zone(rect(x - 6.0, r.y + 8.0, max + 6.0, 40.0), Act::Do(Op::Reveal), "");
            }
        }
        if let Some(b) = &self.batch {
            // how far everything is, along the lower edge
            let part: f32 = self.items.iter().map(|i| &i.state).chain(self.links.iter().map(|l| &l.state)).map(|s| if let State::Busy(p) = s { p.max(0.0) } else { 0.0 }).sum();
            let v = ((b.done as f32 + part) / b.total.max(1) as f32).clamp(0.0, 1.0);
            let w = r.w - 56.0;
            ui.d.b(r.x + 28.0, r.bottom() - 5.5, w, 2.5, th.ink, th.f1, 1.2);
            ui.d.b(r.x + 28.0, r.bottom() - 5.5, w * v, 2.5, tool.hue(), 1.0, 1.2);
        }
    }

    fn draw_toast(&mut self, ui: &mut Ui) {
        let v = self.mo.toast.v;
        let Some(t) = self.toast.as_ref().filter(|_| v > 0.01) else { return };
        let th = ui.th;
        let bw = t.op.as_ref().map_or(0.0, |o| ui.d.text.width(o.0, 13.0, 600) + 26.0);
        let max = (self.w - 80.0 - bw).max(120.0);
        let text = ui.d.short(&t.text, max, 13.0, 500).into_owned();
        let tw = ui.d.text.width(&text, 13.0, 500);
        let w = tw + 36.0 + if bw > 0.0 { bw + 4.0 } else { 0.0 };
        let mid = self.g.page.x + self.g.page.w / 2.0;
        let r = rect((mid - w / 2.0).min(self.w - w - 8.0).max(8.0), mix(20.0, 64.0, v), w, 40.0);
        let op = t.op;
        ui.d.glass(&[Melt { r, round: 20.0, frost: 1.0, tint: th.panel }], PANEL, &th, Look { a: v.clamp(0.0, 1.0), ..Default::default() });
        ui.zone(r, Act::Wall, "");
        ui.d.fade = smooth(0.4, 0.95, v);
        ui.d.text(&text, r.x + 18.0, r.y + 20.0, 13.0, 500, th.ink, 1.0);
        if let Some((label, op)) = op {
            self.chip(ui, rect(r.right() - bw - 6.0, r.y + 6.0, bw, 28.0), label, false, Act::Do(op), r);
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
        let hue = if matches!(self.view, View::Tool(_)) { self.tool.hue() } else { Tool::Recipes.hue() };
        ui.d.fade = v;
        ui.d.ring(6.0, 6.0, self.w - 12.0, self.h - 12.0, hue, 1.0, 18.0, 3.0);
        ui.d.fill(rect(6.0, 6.0, self.w - 12.0, self.h - 12.0), hue, 0.12, 18.0);
        ui.d.fade = 1.0;
        let (w, h) = (240.0, 60.0);
        let r = rect(self.g.page.x + (self.g.page.w - w) / 2.0, self.h / 2.0 - h / 2.0, w, h);
        ui.d.glass(&[Melt { r, round: 30.0, frost: 1.0, tint: th.panel }], PANEL, &th, Look { a: v, ..Default::default() });
        ui.d.text_at(if self.view == View::Tool(Tool::Qr) { "Let go to use as logo" } else { "Let go to add" }, r.x + w / 2.0, r.y + h / 2.0, 16.0, 700, th.ink, v, 0.5);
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
            let (bg, ink, a) = if i == 0 { (th.ink, th.ink, mix(th.f1, th.f2, hv)) } else if danger { (REC, WHITE, 1.0) } else { (th.ink, th.bg, 1.0) };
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
        let w = ui.d.text.width(tip, 12.0, 500) + 22.0;
        let x = (r.x + r.w / 2.0 - w / 2.0).clamp(8.0, (self.w - w - 8.0).max(8.0));
        let y = if r.bottom() + 40.0 < self.h { r.bottom() + 8.0 } else { r.y - 36.0 };
        ui.d.glass(&[Melt { r: rect(x, y, w, 28.0), round: 14.0, frost: 1.0, tint: th.panel }], CAP, &th, Look::default());
        ui.d.text_at(tip, x + w / 2.0, y + 14.0, 12.0, 500, th.ink, 1.0, 0.5);
    }

    /// The flask is white, so on a light background it stands on the dark plate of its icon.
    fn draw_logo(&self, ui: &mut Ui, r: Rect) {
        let Some(l) = self.logo else { return };
        let light = 1.0 - ui.th.dark;
        ui.d.fill(r, [0.11, 0.11, 0.118], light, r.w * 0.23);
        let m = r.w * 0.1 * light;
        ui.d.photo(l.id, rect(r.x + m, r.y + m, r.w - 2.0 * m, r.h - 2.0 * m), [0.0, 0.0, 1.0, 1.0], 0.0, 1.0);
    }

    /* ───────── all tools ───────── */

    fn draw_home(&mut self, ui: &mut Ui) {
        let th = ui.th;
        let g = self.g.page;
        let top = 76.0;
        let tools: Vec<Tool> = self.set.stars.iter().copied().chain(Tool::all().filter(|t| !self.set.stars.contains(t))).collect();
        let pitch = ((self.h - top - 18.0) / tools.len() as f32).clamp(LANE, 72.0);
        for (i, t) in tools.iter().enumerate() {
            let y = top + i as f32 * pitch - self.scroll[1];
            if y > self.h || y + pitch < 0.0 {
                continue;
            }
            let (name, about, icon, hue, _) = t.about();
            let act = Act::Do(Op::Open(*t));
            let (hv, k) = ui.feel(act);
            let (line, h) = (rect(0.0, y, self.w, pitch), pitch - 2.0);
            ui.d.fill(rect(0.0, y, self.w, h), hue, mix(0.07, 0.09, th.dark), 0.0);
            // every lane is cut somewhere else, like clips in a song
            let seed = (i as u32).wrapping_mul(2_654_435_761) >> 8;
            let words = ui.d.text.width(about, 12.0, 500);
            let cut = (g.x + g.w * (0.62 + (seed % 100) as f32 / 100.0 * 0.22)).max(g.x + 58.0 + words + 18.0);
            let gap = if i % 3 == 1 { g.w * 0.07 } else { 0.0 };
            let c = blend(hue, WHITE, 0.16 * hv);
            let ink = deep(hue);
            ui.d.b(-30.0, y, cut + 30.0, h, c, 1.0, 9.0);
            ui.d.b(cut + 2.0 + gap, y, self.w + 40.0 - cut - gap, h, c, 1.0, 9.0);
            let from = g.x + 62.0 + words.max(200.0) + 26.0;
            self.notes(ui, *t, from, y, h, cut + 2.0 + gap, cut - 8.0, ink);
            let (cx, cy) = (g.x + 28.0, y + h / 2.0);
            ui.d.dot(cx, cy, 36.0 * mix(1.0, k, 0.6) * (1.0 + 0.05 * hv), ink, 0.94);
            ui.d.icon_k(icon, cx, cy, 20.0, k, c, 1.0);
            ui.d.text(name, g.x + 58.0, cy - 8.5, 15.5, 700, ink, 1.0);
            ui.d.fit(about, g.x + 58.0, cy + 10.5, g.w - 100.0, 12.0, 500, ink, 0.92);
            ui.zone(line, act, "");
            let star = rect(self.w - 54.0, cy - 18.0, 36.0, 36.0);
            let on = self.set.stars.contains(t);
            let (hs, ks) = ui.feel(Act::Do(Op::Star(*t)));
            if on || hv > 0.01 || hs > 0.01 {
                ui.d.dot(star.x + 18.0, cy, 32.0, c, 1.0);
                ui.d.icon_k(if on { Icon::Starred } else { Icon::Star }, star.x + 18.0, cy, 18.0, ks, ink, if on { 1.0 } else { hv.max(hs) });
            }
            ui.zone(star, Act::Do(Op::Star(*t)), if on { "Take off the favourites" } else { "Favourite" });
        }
        self.most[1] = (top + tools.len() as f32 * pitch + 16.0 - self.h).max(0.0);
        self.scroll[1] = self.scroll[1].clamp(0.0, self.most[1]);
    }
    /// The little marks inside a lane; every tool has its own.
    #[allow(clippy::too_many_arguments)]
    fn notes(&self, ui: &mut Ui, t: Tool, from: f32, y: f32, h: f32, next: f32, end: f32, ink: Rgb) {
        let mut s = (t as u32 + 3).wrapping_mul(0x9e37_79b9);
        let mut r = || {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            (s >> 8) as f32 / 16_777_216.0
        };
        let a = 0.62;
        let mut x = from;
        while x < self.w + 20.0 {
            let (v, u) = (r(), r());
            let hidden = x > end - 20.0 && x < next + 8.0;
            let mid = y + h / 2.0;
            let step = match t as u32 % 4 {
                // bars of sound
                0 => {
                    let tall = h * (0.16 + 0.5 * v);
                    if !hidden { ui.d.b(x, mid - tall / 2.0, 2.6, tall, ink, a, 1.3) }
                    6.0
                }
                // long notes
                1 => {
                    let w = 16.0 + 46.0 * u;
                    if !hidden && x + w < end || x > next { ui.d.b(x, y + 11.0 + (v * 5.0).floor() * (h - 24.0) / 4.0, w, 2.6, ink, a, 1.3) }
                    w + 5.0
                }
                // drums
                2 => {
                    for k in 0..3 {
                        if (v * 8.0) as u32 >> k & 1 == 1 && !hidden { ui.d.b(x, y + 11.0 + k as f32 * (h - 28.0) / 2.0, 3.0, 9.0, ink, a, 1.5) }
                    }
                    11.0
                }
                // dots
                _ => {
                    for k in 0..4 {
                        if (v * 16.0) as u32 >> k & 1 == 1 && !hidden { ui.d.dot(x, y + 12.0 + k as f32 * (h - 24.0) / 3.0, 3.6, ink, a) }
                    }
                    9.0
                }
            };
            x += step;
        }
    }

    /* ───────── pictures ───────── */

    /// An empty list says what goes into it.
    fn draw_empty(&mut self, ui: &mut Ui, t: Tool) {
        let th = ui.th;
        let g = self.g.page;
        let r = rect(g.x, 76.0, g.w, (self.h - 76.0 - 84.0).max(160.0));
        let act = Act::Do(Op::Add);
        let (hv, k) = ui.feel(act);
        let hue = t.hue();
        ui.d.fill(r, hue, mix(0.1, 0.15, hv), 20.0);
        ui.d.ring(r.x, r.y, r.w, r.h, hue, mix(0.35, 0.8, hv), 20.0, 1.5);
        let (cx, cy) = r.mid();
        ui.d.dot(cx, cy - 46.0, 76.0 * k, hue, 1.0);
        ui.d.icon_k(t.about().2, cx, cy - 46.0, 38.0, k, deep(hue), 1.0);
        let what = if t == Tool::Rename { "files" } else if t.takes(false) { "photos" } else { "videos" };
        ui.d.text_at(&format!("Drop {what} here"), cx, cy + 20.0, 20.0, 700, th.ink, 1.0, 0.5);
        ui.d.text_at(if r.w > 380.0 { "Or click to choose them. Folders work too. The originals are never changed." } else { "Or click to choose them." }, cx, cy + 46.0, 13.0, 400, th.ink, INK2, 0.5);
        ui.zone(r, act, "");
        self.most[1] = 0.0;
    }

    fn draw_grid(&mut self, ui: &mut Ui, t: Tool) {
        if self.shown().count() == 0 {
            return self.draw_empty(ui, t);
        }
        let th = ui.th;
        let g = self.g.page;
        let n = ((g.w + 12.0) / 186.0).floor().max(1.0);
        let w = (g.w + 12.0) / n - 12.0;
        let (ph, h) = (w * 0.74, w * 0.74 + 50.0);
        let top = 76.0;
        let names = if t == Tool::Rename { Some(self.rec().out.clone()) } else { None };
        let (scroll, hue, now) = (self.scroll[1], t.hue(), self.now);
        let mut i = 0usize;
        let mut acts = vec![];
        for it in self.items.iter().filter(|i| t.takes(i.video)) {
            let (x, y) = (g.x + (i as f32 % n) * (w + 12.0), top + (i as f32 / n).floor() * (h + 10.0) - scroll);
            i += 1;
            if y > self.h || y + h < 0.0 {
                continue;
            }
            let r = rect(x, y, w, h);
            let act = Act::Do(Op::Choose(it.id));
            let (hv, k) = ui.feel(act);
            let pic = rect(x, y, w, ph).grow((k - 1.0) * 12.0);
            ui.d.fill(pic, th.ink, mix(0.055, 0.1, hv), 14.0);
            let shape = if t.is_recipe() { it.seen.or(it.tex) } else { it.tex };
            match shape {
                Some(tex) => {
                    let p = inside(pic.grow(-8.0), tex.w as f32, tex.h as f32);
                    ui.d.photo(tex.id, p, [0.0, 0.0, 1.0, 1.0], 6.0, 1.0);
                    if t == Tool::Split {
                        self.cuts(ui, it, p);
                    }
                }
                None if it.bad.is_some() => ui.d.icon(Icon::Warn, x + w / 2.0, y + ph / 2.0, 30.0, th.ink, 0.5),
                None => {
                    let a = (now * 1.1 % 1.0) as f32;
                    ui.d.arc(x + w / 2.0, y + ph / 2.0, 11.0, 2.6, th.ink, 0.5, a, a + 0.7);
                }
            }
            if it.video && let Some(v) = &it.clip {
                let s = clock(v.secs);
                let tw = ui.d.text.width(&s, 11.0, 600) + 14.0;
                ui.d.b(x + w - tw - 8.0, y + ph - 27.0, tw, 19.0, BLACK, 0.62, 9.5);
                ui.d.num(&s, x + w - 15.0, y + ph - 17.5, 11.0, 600, WHITE, 1.0, 1.0);
            }

            // two lines: the name, and what became of it
            let ty = y + ph + 15.0;
            let name = names.as_ref().map_or(files::name(&it.path), |o| {
                let e = it.path.extension().map_or(String::new(), |e| format!(".{}", e.to_string_lossy()));
                wizlab_engine::recipe::rename(&o.names, &it.path, i as u32 - 1 + o.first, it.w, it.h) + &e
            });
            ui.d.fit(&name, x + 4.0, ty, w - 8.0, 12.5, 600, th.ink, 1.0);
            let bad = it.bad.as_ref().or(if let State::Failed(e) = &it.state { Some(e) } else { None });
            let line = match (&it.state, bad) {
                (_, Some(e)) => e.clone(),
                (State::Waiting, _) => "Waiting".into(),
                (State::Busy(p), _) => if *p >= 0.0 { format!("{:.0}%", p * 100.0) } else { "Working…".into() },
                (State::Done(note, after), _) => if t == Tool::Private || t == Tool::Split || t == Tool::Rename { note.clone() } else { format!("{}  {}", files::size(*after), less(it.bytes, *after)) },
                _ if t == Tool::Private => it.found.as_ref().map_or("Looking…".into(), |f| f.words()),
                _ if t == Tool::Rename => files::name(&it.path),
                _ if it.w > 0 => format!("{} × {}  {}", it.w, it.h, files::size(it.bytes)),
                _ => files::size(it.bytes),
            };
            let (c, a) = if bad.is_some() { (REC, 1.0) } else { (th.ink, INK2) };
            ui.d.fit(&line, x + 4.0, ty + 17.5, w - 8.0, 11.5, 400, c, a);

            match &it.state {
                State::Done(..) => {
                    ui.d.dot(x + 20.0, y + 20.0, 24.0, hue, 1.0);
                    ui.d.icon(Icon::Check, x + 20.0, y + 20.0, 15.0, deep(hue), 1.0);
                }
                State::Busy(p) => {
                    ui.d.dot(x + 20.0, y + 20.0, 26.0, BLACK, 0.55);
                    let (a, b) = if *p >= 0.0 { (0.0, *p) } else { let a = (now * 1.1 % 1.0) as f32; (a, a + 0.7) };
                    ui.d.arc(x + 20.0, y + 20.0, 9.0, 2.6, WHITE, 1.0, a, b);
                }
                _ => {}
            }
            acts.push((r, act));
            if matches!(it.state, State::Busy(_) | State::Waiting) {
                continue;
            }
            let c = rect(x + w - 34.0, y + 6.0, 28.0, 28.0);
            let drop = Act::Do(Op::Remove(it.id));
            let (hc, kc) = ui.feel(drop);
            let a = hv.max(hc);
            ui.d.dot(c.x + 14.0, c.y + 14.0, 24.0 * kc, BLACK, 0.62 * a);
            ui.d.icon_k(Icon::Close, c.x + 14.0, c.y + 14.0, 13.0, kc, WHITE, a);
            acts.push((c, drop));
            if !it.out.is_empty() {
                let c = rect(x + w - 64.0, y + 6.0, 28.0, 28.0);
                let show = Act::Do(Op::Show(it.id));
                let (hc, kc) = ui.feel(show);
                let a = a.max(hc);
                ui.d.dot(c.x + 14.0, c.y + 14.0, 24.0 * kc, BLACK, 0.62 * a);
                ui.d.icon_k(Icon::Folder, c.x + 14.0, c.y + 14.0, 14.0, kc, WHITE, a);
                acts.push((c, show));
            }
        }
        for (r, a) in acts {
            ui.zone(r, a, if matches!(a, Act::Do(Op::Show(_))) { "Show in folder" } else { "" });
        }
        let rows = (i as f32 / n).ceil();
        self.most[1] = (top + rows * (h + 10.0) + 84.0 - self.h).max(0.0);
        self.scroll[1] = self.scroll[1].clamp(0.0, self.most[1]);
    }
    /// Lines where a picture will be cut apart.
    fn cuts(&self, ui: &mut Ui, it: &Item, p: Rect) {
        let (at, tile) = crate::work::slices(&self.set).plan(it.w.max(1));
        let k = p.w / it.w.max(1) as f32;
        for x in at.iter().skip(1) {
            let x = p.x + *x as f32 * k;
            if x < p.right() {
                ui.d.b(x - 1.5, p.y, 3.0, p.h, BLACK, 0.35, 0.0);
                ui.d.b(x - 0.75, p.y, 1.5, p.h, WHITE, 1.0, 0.0);
            }
        }
        // the sides that fall away
        if !self.set.split.3 && let (Some(a), Some(b)) = (at.first(), at.last()) {
            ui.d.b(p.x, p.y, *a as f32 * k, p.h, BLACK, 0.6, 0.0);
            let end = p.x + (*b as f32 + tile as f32) * k;
            ui.d.b(end, p.y, (p.right() - end).max(0.0), p.h, BLACK, 0.6, 0.0);
        }
    }

    /* ───────── one picture or video, large ───────── */

    fn draw_big(&mut self, ui: &mut Ui) {
        let th = ui.th;
        let g = self.g.page;
        let b = self.big.as_ref().unwrap();
        let id = b.id;
        let Some(k) = self.items.iter().position(|i| i.id == id) else { return };
        let (video, many) = (self.items[k].video, self.shown().count() > 1);
        let name = files::name(&self.items[k].path);
        let y = 76.0;
        ui.button(rect(g.x, y, 32.0, 32.0), if many { Icon::Grid } else { Icon::Close }, 17.0, Act::Do(if many { Op::Back } else { Op::Remove(id) }), true, 1.0, if many { "All of them" } else { "Remove" });
        let mut right = g.right();
        if many {
            ui.button(rect(right - 32.0, y, 32.0, 32.0), Icon::Right, 17.0, Act::Do(Op::Next(true)), true, 1.0, "Next");
            ui.button(rect(right - 68.0, y, 32.0, 32.0), Icon::Left, 17.0, Act::Do(Op::Next(false)), true, 1.0, "Previous");
            right -= 78.0;
        }
        ui.d.fit(&name, g.x + 42.0, y + 16.0, right - g.x - 46.0, 14.0, 600, th.ink, 1.0);
        let strip = if video { 86.0 } else { 0.0 };
        let room = rect(g.x, y + 42.0, g.w, (self.h - y - 42.0 - 82.0 - strip).max(60.0));
        ui.d.fill(room, th.ink, 0.055, 16.0);
        let b = self.big.as_ref().unwrap();
        let it = &self.items[k];
        let full = [0.0, 0.0, 1.0, 1.0];
        let area = room.grow(-10.0);

        if video {
            let t = b.gif.as_ref().map(|g| g.tex).or(b.before).or(it.tex);
            if let Some(t) = t {
                ui.d.photo(t.id, inside(area, t.w as f32, t.h as f32), full, 8.0, 1.0);
            }
            if b.making {
                self.spinner(ui, room);
            }
            let Some(v) = it.clip.clone() else { return };
            let (from, to) = it.cut;
            let to = if self.tool == Tool::Gif { to.min(from + LONGEST) } else { to };
            let head = b.head;
            let strip: Vec<Option<Tex>> = b.strip.clone();
            let r = rect(g.x + 14.0, room.bottom() + 12.0, g.w - 28.0, 50.0);
            ui.zone(r, Act::TrimAll, "");
            let each = r.w / strip.len() as f32;
            ui.d.fill(r, th.ink, 0.12, 8.0);
            for (i, t) in strip.iter().enumerate() {
                if let Some(t) = t {
                    // every cell is filled; what sticks out is left away
                    let (ca, ta) = (each / r.h, t.w as f32 / t.h.max(1) as f32);
                    let uv = if ta > ca { let w = ca / ta; [(1.0 - w) / 2.0, 0.0, (1.0 + w) / 2.0, 1.0] } else { let h = ta / ca; [0.0, (1.0 - h) / 2.0, 1.0, (1.0 + h) / 2.0] };
                    ui.d.photo(t.id, rect(r.x + i as f32 * each, r.y, each + 0.5, r.h), uv, 0.0, 1.0);
                }
            }
            let x = |t: f64| r.x + (t / v.secs) as f32 * r.w;
            let (a, z) = (x(from), x(to));
            ui.d.b(r.x, r.y, a - r.x, r.h, th.bg, 0.72, 0.0);
            ui.d.b(z, r.y, r.right() - z, r.h, th.bg, 0.72, 0.0);
            let hue = self.tool.hue();
            ui.d.ring(a - 1.0, r.y - 2.0, z - a + 2.0, r.h + 4.0, hue, 1.0, 6.0, 3.0);
            ui.d.b(x(head) - 1.0, r.y - 4.0, 2.0, r.h + 8.0, WHITE, 1.0, 1.0);
            for (at, act, left) in [(a, Act::TrimFrom, true), (z, Act::TrimTo, false)] {
                let (hv, _) = ui.feel(act);
                let h = rect(if left { at - 13.0 } else { at }, r.y - 2.0, 13.0, r.h + 4.0);
                ui.d.fill(h, blend(hue, WHITE, 0.3 * hv), 1.0, 5.0);
                ui.d.b(h.x + 5.5, h.y + 18.0, 2.0, h.h - 36.0, deep(hue), 1.0, 1.0);
                ui.zone(h.grow(6.0), act, "");
            }
            let ty = r.bottom() + 13.0;
            ui.d.num(&clock(from), r.x, ty, 12.0, 600, th.ink, 1.0, 0.0);
            ui.d.num(&format!("{:.1} s of {:.1} s", to - from, v.secs), r.x + r.w / 2.0, ty, 12.0, 600, th.ink, 1.0, 0.5);
            ui.d.num(&clock(to), r.right(), ty, 12.0, 600, th.ink, 1.0, 1.0);
            return;
        }

        let before = b.before.or(it.tex);
        let after = b.after.or(it.seen).filter(|_| self.tool.is_recipe());
        let (real, bad, split, making, bytes) = (b.real.filter(|_| self.tool.is_recipe()), b.bad.clone().or(it.bad.clone()), b.split, b.making, it.bytes);
        let (w, h) = (it.w, it.h);
        let first = format!("{w} × {h}   {}", files::size(bytes));
        match (before, after) {
            (Some(x), Some(z)) if ((x.w as f32 / x.h as f32) / (z.w as f32 / z.h as f32) - 1.0).abs() < 0.015 => {
                // the same shape: one line between what was and what will be
                let p = inside(area, x.w as f32, x.h as f32);
                ui.d.photo(x.id, p, full, 8.0, 1.0);
                let at = p.x + p.w * split;
                ui.d.clip(rect(at, p.y, p.right() - at, p.h), 0.0, 0.0);
                ui.d.b(p.x, p.y, p.w, p.h, th.bg, 1.0, 8.0);
                ui.d.photo(z.id, p, full, 8.0, 1.0);
                ui.d.unclip();
                let act = Act::Compare;
                let (hv, _) = ui.feel(act);
                ui.d.b(at - 2.0, p.y, 4.0, p.h, BLACK, 0.25, 0.0);
                ui.d.b(at - 1.0, p.y, 2.0, p.h, WHITE, 1.0, 0.0);
                let (cy, s) = (p.y + p.h / 2.0, 34.0 + 4.0 * hv);
                ui.d.soft(at - s / 2.0, cy - s / 2.0 + 2.0, s, s, BLACK, 0.4, s / 2.0, 8.0);
                ui.d.dot(at, cy, s, WHITE, 1.0);
                ui.d.icon(Icon::Left, at - 7.0, cy, 14.0, BLACK, 0.8);
                ui.d.icon(Icon::Right, at + 7.0, cy, 14.0, BLACK, 0.8);
                ui.zone(p, act, "");
                self.label(ui, rect(p.x, p.y, p.w, p.h), &format!("Before   {first}"), false);
            }
            (_, Some(z)) => {
                let p = inside(area, z.w as f32, z.h as f32);
                ui.d.photo(z.id, p, full, 8.0, 1.0);
            }
            (Some(x), None) => {
                let p = inside(area, x.w as f32, x.h as f32);
                ui.d.photo(x.id, p, full, 8.0, 1.0);
                if self.tool == Tool::Split {
                    self.cuts(ui, &self.items[k], p);
                }
                self.label(ui, area, &first, false);
            }
            _ => self.spinner(ui, room),
        }
        if let Some(e) = bad {
            self.label(ui, area, &e, true);
        } else if let Some((w, h, size)) = real {
            self.label(ui, area, &format!("After   {w} × {h}   {}   {}", files::size(size), less(bytes, size)), true);
        } else if making {
            self.label(ui, area, "Working out the size…", true);
        } else if self.tool == Tool::Private && let Some(f) = &self.items[k].found {
            let s = f.words();
            self.label(ui, area, &s, true);
        }
    }
    fn label(&self, ui: &mut Ui, r: Rect, s: &str, right: bool) {
        let s = ui.d.short(s, r.w - 40.0, 12.0, 600).into_owned();
        let w = ui.d.text.width(&s, 12.0, 600) + 22.0;
        // the one on the right sits lower when both do not fit beside each other
        let b = rect(if right { r.right() - w - 8.0 } else { r.x + 8.0 }, if right { r.bottom() - 34.0 } else { r.y + 8.0 }, w, 26.0);
        ui.d.fill(b, BLACK, 0.66, 13.0);
        ui.d.text(&s, b.x + 11.0, b.y + 13.0, 12.0, 600, WHITE, 1.0);
    }
    fn spinner(&self, ui: &mut Ui, r: Rect) {
        let (x, y) = r.mid();
        let a = (self.now * 1.1 % 1.0) as f32;
        ui.d.dot(x, y, 46.0, BLACK, 0.5);
        ui.d.arc(x, y, 14.0, 3.0, WHITE, 1.0, a, a + 0.7);
    }

    /* ───────── links ───────── */

    fn draw_links(&mut self, ui: &mut Ui) {
        let th = ui.th;
        let g = self.g.page;
        let hue = self.tool.hue();
        let r = rect(g.x, 76.0, g.w, 46.0);
        // drawn last, because rows go under it
        let (top, h) = (r.bottom() + 12.0, 58.0);
        let mut acts = vec![];
        for (i, l) in self.links.iter().enumerate() {
            let y = top + i as f32 * (h + 4.0) - self.scroll[1];
            if y > self.h || y + h < 0.0 {
                continue;
            }
            // a clip that fills up while it arrives
            let c = Tool::all().nth(1 + i % 12).map_or(hue, |t| t.hue());
            let b = rect(g.x, y, g.w, h);
            ui.d.fill(b, c, 0.26, 10.0);
            let part = match &l.state { State::Done(..) => 1.0, State::Busy(p) => p.max(0.0), _ => 0.0 };
            if part > 0.0 {
                ui.d.clip(rect(b.x, b.y, b.w * part, b.h), 0.0, 0.0);
                ui.d.fill(b, c, 1.0, 10.0);
                ui.d.unclip();
            }
            let title = if l.title.is_empty() { l.url.trim_start_matches("https://").trim_start_matches("www.") } else { &l.title };
            let place = l.place.map_or(String::new(), |p| format!("{} of {}   ", p.0, p.1));
            let (line, bad) = match &l.state {
                State::Failed(e) => (e.clone(), true),
                State::Done(n, size) => (format!("{n}   {}", files::size(*size)), false),
                State::Waiting => ("Waiting".into(), false),
                State::Busy(p) => (place + &if !l.busy.is_empty() { l.busy.to_string() } else if *p >= 0.0 { format!("{:.0}%", p * 100.0) } else { "Looking at the page…".into() }, false),
                State::Idle => ("Ready".into(), false),
            };
            let line = if l.note.is_empty() { line } else { format!("{line}   {}", l.note) };
            let w = g.w - 100.0;
            // the words change their colour where the clip has arrived
            for (ink, from, to) in [(th.ink, b.x + b.w * part, b.right()), (deep(c), b.x, b.x + b.w * part)] {
                ui.d.clip(rect(from, b.y, (to - from).max(0.0), b.h), 0.0, 0.0);
                ui.d.fit(title, b.x + 16.0, b.y + 20.0, w, 13.5, 700, ink, 1.0);
                ui.d.fit(&line, b.x + 16.0, b.y + 39.5, w, 12.0, 500, if bad { blend(REC, th.ink, 0.35) } else { ink }, 0.9);
                ui.d.unclip();
            }
            let ink = if part >= 1.0 { deep(c) } else { th.ink };
            let mut x = b.right() - 42.0;
            if matches!(l.state, State::Busy(p) if p < 0.0) {
                let a = (self.now * 1.1 % 1.0) as f32;
                ui.d.arc(x + 18.0, b.y + h / 2.0, 9.0, 2.6, th.ink, 0.9, a, a + 0.7);
            } else if !matches!(l.state, State::Busy(_) | State::Waiting) {
                acts.push((rect(x, b.y + 11.0, 36.0, 36.0), Icon::Close, Op::Remove(l.id), ink, "Take off the list"));
                x -= 38.0;
                if !l.out.is_empty() {
                    acts.push((rect(x, b.y + 11.0, 36.0, 36.0), Icon::Folder, Op::Show(l.id), ink, "Show in folder"));
                }
            }
        }
        for (r, icon, op, ink, tip) in acts {
            let (hv, k) = ui.feel(Act::Do(op));
            ui.d.dot(r.x + 18.0, r.y + 18.0, 32.0, ink, 0.14 * hv);
            ui.d.icon_k(icon, r.x + 18.0, r.y + 18.0, 16.0, k, ink, mix(0.75, 1.0, hv));
            ui.zone(r, Act::Do(op), tip);
        }
        self.most[1] = (top + self.links.len() as f32 * (h + 4.0) + 84.0 - self.h).max(0.0);
        self.scroll[1] = self.scroll[1].clamp(0.0, self.most[1]);

        ui.d.b(g.x - 4.0, 60.0, g.w + 8.0, r.bottom() - 56.0, th.bg, if self.scroll[1] > 0.5 { 0.9 } else { 0.0 }, 0.0);
        let key = (0, Key::Links);
        let on = self.typing == Some(key);
        ui.d.fill(r, th.bg, 1.0, 14.0);
        ui.d.fill(r, th.ink, if on { th.f2 } else { th.f1 }, 14.0);
        ui.d.ring(r.x, r.y, r.w, r.h, hue, if on { 1.0 } else { 0.45 }, 14.0, 1.6);
        ui.d.icon(Icon::Download, r.x + 23.0, r.y + 23.0, 19.0, hue, 1.0);
        ui.zone(r, Act::Type(0, Key::Links), "");
        let mut f = self.fields.remove(&key).unwrap_or_default();
        ui.field(&mut f, rect(r.x + 42.0, r.y, r.w - 130.0, r.h), 14.0, 500, on, "Paste links here, as many as you like", 1.0);
        self.fields.insert(key, f);
        self.chip(ui, rect(r.right() - 78.0, r.y + 8.0, 68.0, 30.0), "Paste", false, Act::Do(Op::Paste), r);

        if self.links.is_empty() {
            let (cx, cy) = (g.x + g.w / 2.0, (r.bottom() + self.h - 80.0) / 2.0);
            ui.d.dot(cx, cy - 40.0, 76.0, hue, 1.0);
            ui.d.icon(Icon::Download, cx, cy - 40.0, 38.0, deep(hue), 1.0);
            ui.d.text_at("Videos and sound from almost any link", cx, cy + 24.0, 19.0, 700, th.ink, 1.0, 0.5);
            for (i, s) in ["YouTube, TikTok, Facebook, Instagram, X, Pinterest, Vimeo and over a thousand more.", "For other pages, WizLab looks for the video inside them."].iter().enumerate() {
                let s = ui.d.short(s, g.w - 20.0, 13.0, 400).into_owned();
                ui.d.text_at(&s, cx, cy + 50.0 + i as f32 * 19.0, 13.0, 400, th.ink, INK2, 0.5);
            }
        }
    }

    fn draw_qr(&mut self, ui: &mut Ui) {
        let th = ui.th;
        let g = self.g.page;
        let s = (self.h - 76.0 - 96.0).min(g.w).clamp(120.0, 520.0);
        let r = rect(g.x + (g.w - s) / 2.0, 76.0 + ((self.h - 76.0 - 84.0 - s) / 2.0).max(0.0), s, s);
        self.most[1] = 0.0;
        if let Some(t) = self.qr {
            ui.d.soft(r.x, r.y + 10.0, s, s, BLACK, 0.3, 28.0, 40.0);
            ui.d.fill(r, WHITE, 1.0, 28.0);
            ui.d.photo(t.id, r.grow(-10.0), [0.0, 0.0, 1.0, 1.0], 18.0, 1.0);
            return;
        }
        let hue = self.tool.hue();
        ui.d.fill(r, hue, 0.12, 28.0);
        ui.d.ring(r.x, r.y, r.w, r.h, hue, 0.4, 28.0, 1.5);
        let (cx, cy) = r.mid();
        ui.d.dot(cx, cy - 36.0, 76.0, hue, 1.0);
        ui.d.icon(Icon::Qr, cx, cy - 36.0, 38.0, deep(hue), 1.0);
        let text = self.qr_bad.clone().unwrap_or("One moment…".into());
        for (i, l) in ui.wrap(&text, r.w - 40.0, 14.0, 500).iter().enumerate() {
            ui.d.text_at(l, cx, cy + 28.0 + i as f32 * 20.0, 14.0, 500, th.ink, 0.9, 0.5);
        }
    }

    /* ───────── history and settings ───────── */

    fn draw_history(&mut self, ui: &mut Ui) {
        let th = ui.th;
        let g = self.g.page;
        if self.history.is_empty() {
            let (cx, cy) = (g.x + g.w / 2.0, self.h / 2.0);
            ui.d.icon(Icon::Clock, cx, cy - 34.0, 52.0, th.ink, 0.5);
            ui.d.text_at("Nothing was made yet", cx, cy + 16.0, 19.0, 700, th.ink, 1.0, 0.5);
            ui.d.text_at("Files that WizLab makes are listed here, on this computer only.", cx, cy + 41.0, 13.0, 400, th.ink, INK2, 0.5);
            self.most[1] = 0.0;
            return;
        }
        let y0 = 80.0 - self.scroll[1];
        let w = ui.d.text.width("Save as a table", 12.5, 600) + 24.0;
        self.chip(ui, rect(g.x, y0, w, 30.0), "Save as a table", false, Act::Do(Op::Report), g);
        self.chip(ui, rect(g.x + w + 8.0, y0, 66.0, 30.0), "Clear", false, Act::Do(Op::AskClearHistory), g);
        let (top, h) = (y0 + 42.0, 54.0);
        for (i, e) in self.history.iter().enumerate() {
            let y = top + i as f32 * (h + 3.0);
            if y > self.h || y + h < 0.0 {
                continue;
            }
            let t = Tool::all().find(|t| e.tool.starts_with(t.name())).unwrap_or(Tool::Recipes);
            let act = Act::Do(Op::Show(i as u32));
            let (hv, k) = ui.feel(act);
            let b = rect(g.x, y, g.w, h);
            ui.d.fill(b, t.hue(), mix(0.14, 0.24, hv), 10.0);
            ui.d.b(b.x, b.y, 5.0, h, t.hue(), 1.0, 2.5);
            ui.d.icon_k(t.about().2, b.x + 28.0, b.y + h / 2.0, 20.0, k, blend(t.hue(), th.ink, 0.25 * (1.0 - th.dark) * 2.0), 1.0);
            let name = e.to.as_deref().map_or(e.from.clone(), |p: &Path| files::name(p));
            let rw = 118.0;
            ui.d.fit(&name, b.x + 52.0, b.y + 18.5, g.w - 70.0 - rw, 13.0, 600, th.ink, 1.0);
            let (c, a) = if e.to.is_none() { (blend(REC, th.ink, 0.2), 1.0) } else { (th.ink, INK2) };
            ui.d.fit(&format!("{}   {}", e.tool, e.note), b.x + 52.0, b.y + 36.5, g.w - 70.0 - rw, 12.0, 400, c, a);
            ui.d.num(&ago(e.when), b.right() - 14.0, b.y + 18.5, 12.0, 500, th.ink, INK2, 1.0);
            if e.after > 0 {
                ui.d.num(&if e.after < e.before { format!("{}  {}", files::size(e.after), less(e.before, e.after)) } else { files::size(e.after) }, b.right() - 14.0, b.y + 36.5, 12.0, 500, th.ink, 0.9, 1.0);
            }
            if e.to.is_some() {
                ui.zone(b, act, "");
            }
        }
        self.most[1] = (top + self.scroll[1] + self.history.len() as f32 * (h + 3.0) + 24.0 - self.h).max(0.0);
        self.scroll[1] = self.scroll[1].clamp(0.0, self.most[1]);
    }

    fn draw_settings(&mut self, ui: &mut Ui) {
        let th = ui.th;
        let g = self.g.page;
        let w = g.w.min(560.0);
        let all = rect(g.x, 60.0, g.w, self.h - 60.0);
        let mut p = Pen { x: g.x + (g.w - w) / 2.0 + 20.0, y: 92.0 - self.scroll[1], w: w - 40.0, inside: all };
        let start = p.y;
        // the cards are drawn a moment before what is on them, with the height they had last time
        for (i, c) in self.cards.iter().enumerate() {
            let _ = i;
            ui.d.fill(rect(p.x - 20.0, c.0 - self.scroll[1], w, c.1), th.ink, mix(0.05, 0.07, th.dark), 18.0);
        }
        let mut cards = vec![];
        let scroll = self.scroll[1];
        let mut from = p.y;
        let mut card = |p: &mut Pen| {
            cards.push((from - 16.0 + scroll, p.y - from + 24.0));
            p.gap(36.0);
            from = p.y;
        };
        self.head(ui, &mut p, "Look");
        self.choice(ui, &mut p, 0, Key::Look, &[(0, "Like the system"), (1, "Light"), (2, "Dark")]);
        card(&mut p);

        self.head(ui, &mut p, "New files");
        let n = self.set.folder.display().to_string();
        self.wide(ui, &mut p, Icon::Folder, &n, Op::Folder);
        self.head(ui, &mut p, "Added to their names");
        self.input(ui, &mut p, 0, Key::Suffix, "Nothing", "");
        self.note(ui, &mut p, "WizLab always makes new files. If a name is taken, the new file gets a number.");
        card(&mut p);

        self.head(ui, &mut p, "New versions");
        self.toggle(ui, &mut p, 0, Key::Updates, "Look for a new WizLab once a day");
        p.gap(4.0);
        self.wide(ui, &mut p, Icon::Again, if self.installing.is_some() { "The update is on its way…" } else { "Look now" }, Op::CheckUpdate);
        self.note(ui, &mut p, "Only the list of versions is read from GitHub. Nothing about you or your files is sent, and nothing is installed before you agree.");
        card(&mut p);

        self.head(ui, &mut p, "Helpers");
        for (on, name, what) in [(self.helpers.0, "ffmpeg", "videos and GIFs"), (self.helpers.1, "yt-dlp", "downloads")] {
            let (x, y) = (p.x, p.y);
            p.gap(28.0);
            ui.d.dot(x + 9.0, y + 12.0, 9.0, if on { Tool::Crop.hue() } else { REC }, 1.0);
            ui.d.text(name, x + 24.0, y + 12.0, 13.0, 600, th.ink, 1.0);
            ui.d.text_at(if on { what } else { "not found" }, x + p.w - 2.0, y + 12.0, 13.0, 400, th.ink, INK2, 1.0);
        }
        p.gap(6.0);
        if !(self.helpers.0 && self.helpers.1) && cfg!(target_os = "macos") {
            self.note(ui, &mut p, "Install them in Terminal with: brew install ffmpeg yt-dlp");
        }
        self.wide(ui, &mut p, Icon::Download, "Update the downloader", Op::RenewTools);
        self.note(ui, &mut p, "Sites change often. When downloads stop working, this usually helps.");
        card(&mut p);

        self.draw_logo(ui, rect(p.x - 6.0, p.y - 4.0, 72.0, 72.0));
        ui.d.text("WizLab", p.x + 76.0, p.y + 20.0, 18.0, 700, th.ink, 1.0);
        ui.d.text(&format!("Version {}, made by Adzim", env!("CARGO_PKG_VERSION")), p.x + 76.0, p.y + 42.0, 13.0, 400, th.ink, INK2);
        p.gap(68.0);
        card(&mut p);
        self.cards = cards;
        self.most[1] = (p.y - start + 92.0 - self.h).max(0.0);
        self.scroll[1] = self.scroll[1].clamp(0.0, self.most[1]);
    }
}
