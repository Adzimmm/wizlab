//! The pages of the tools. They are arranged like those of WizLab for Mac: one column of cards, with the button in a bar below.

use crate::app::*;
use crate::gfx::*;
use crate::parts::*;
use crate::ui::*;
use crate::views::{HERE, SHOW, clock, heading, inside, plural};
use std::sync::atomic::Ordering::Relaxed;
use wizlab_engine::images::Format;
use wizlab_engine::recipe::*;
use wizlab_engine::{download, files};

const LONG: [(usize, &str); 6] = [(0, "Original size"), (1, "3840 px"), (2, "2560 px"), (3, "1920 px"), (4, "1280 px"), (5, "800 px")];
const LARGE: [(usize, &str); 5] = [(0, "Any size"), (1, "200 KB"), (2, "500 KB"), (3, "1 MB"), (4, "2 MB")];

/// How much smaller, in words.
fn saved(before: u64, after: u64) -> String {
    if after < before { format!("{:.0}%", ((1.0 - after as f64 / before.max(1) as f64) * 100.0).min(99.0)) } else { "0%".into() }
}

impl App {
    pub fn draw_tool(&mut self, ui: &mut Ui, t: Tool) {
        match t {
            Tool::Split => self.draw_split(ui),
            Tool::Gif | Tool::Video => self.draw_clip(ui, t),
            Tool::Download => self.draw_download(ui),
            Tool::Qr => self.draw_qr(ui),
            _ => self.draw_batch(ui, t),
        }
    }

    /* ───────── many pictures at once ───────── */

    fn draw_batch(&mut self, ui: &mut Ui, t: Tool) {
        let about = t.about();
        let mut p = self.column(900.0, 22.0);
        self.way_back(ui, &p);
        heading(ui, &mut p, about.name, about.sub, about.icon, about.tile);
        let r = p.row(26.0);
        let busy = self.batch.is_some();
        let done = !busy && self.shown().any(|i| matches!(i.state, State::Done(..)));
        badge(ui, r.x, r.y, if busy { "Processing" } else if done { "Completed" } else { "Ready" }, busy, done, self.now);
        let s = "Processed locally";
        let w = ui.d.text.width(s, 11.5, 400);
        ui.d.icon(Icon::Lock, r.right() - w - 13.0, r.y + 13.0, 15.0, ui.th.ink, INK2);
        ui.d.text(s, r.right() - w, r.y + 13.0, 11.5, 400, ui.th.ink, INK2);

        self.card(ui, &mut p, 24.0, 18.0, |a, ui, p| {
            if t == Tool::Recipes {
                title(ui, p, "Choose a recipe");
                a.recipes(ui, p);
            }
            let (one, two) = match t {
                Tool::Rename => ("Drop files here", "Images and videos · folders work too"),
                _ if cfg!(target_os = "macos") => ("Drop images here", "SVG · RAW · PNG · JPEG · HEIC · WebP · more"),
                _ => ("Drop images here", "SVG · PNG · JPEG · HEIC · WebP · TIFF · more"),
            };
            a.drop_area(ui, p, one, two, if matches!(t, Tool::Convert | Tool::Rename) { Icon::Photos } else { Icon::PhotoPlus }, "Choose files");
            a.selected(ui, p, t);
            if t != Tool::Recipes {
                line(ui, p);
                a.options(ui, p, t);
            }
            line(ui, p);
            a.save_to(ui, p);
        });
        if t != Tool::Rename {
            self.preview(ui, &mut p, t);
        }
        self.results(ui, &mut p, t);
        if t == Tool::Recipes {
            self.card(ui, &mut p, 24.0, 18.0, |a, ui, p| a.recipe_steps(ui, p));
            self.card(ui, &mut p, 24.0, 16.0, |a, ui, p| a.watched(ui, p));
        }
        signed(ui, &mut p, Icon::Lock, &format!("Processed on {HERE}. Originals are never changed; only new files are saved."));
        self.finish(&p);
    }

    /// The files that were chosen: how many, and a small picture of each.
    fn selected(&mut self, ui: &mut Ui, p: &mut Pen, t: Tool) {
        let n = self.shown().count();
        if n == 0 {
            return;
        }
        let th = ui.th;
        let what = if t == Tool::Rename { "file" } else { "image" };
        let r = p.row(30.0);
        ui.d.text(&format!("{} selected", plural(n, what)), r.x, r.y + 15.0, 13.5, 600, th.ink, 1.0);
        soft_right(ui, r.right(), r.y + 15.0, None, "Clear", Act::Do(Op::Clear), "");
        p.near(10.0);

        let cols = ((p.w + 10.0) / 142.0).floor().max(1.0);
        let w = (p.w + 10.0) / cols - 10.0;
        let (ph, h) = (w * 0.68, w * 0.68 + 40.0);
        let all = self.more & 1 == 1;
        let most = if all { n } else { n.min(cols as usize * 2) };
        let rows = (most as f32 / cols).ceil();
        let area = p.row(rows * (h + 10.0) - 10.0);
        let out = if t == Tool::Rename { Some(self.rec().out.clone()) } else { None };
        let (now, big) = (self.now, self.big.as_ref().map(|b| b.id));
        for (i, it) in self.items.iter().filter(|i| t.takes(i.video)).take(most).enumerate() {
            let (x, y) = (area.x + (i as f32 % cols) * (w + 10.0), area.y + (i as f32 / cols).floor() * (h + 10.0));
            if y > self.h || y + h < 0.0 {
                continue;
            }
            let act = Act::Do(Op::Choose(it.id));
            let (hv, _) = ui.feel(act);
            let on = big == Some(it.id) && t != Tool::Rename;
            let pic = rect(x, y, w, ph);
            ui.d.fill(pic, th.ink, mix(0.05, 0.1, hv), 12.0);
            if on {
                ui.d.ring(x - 2.0, y - 2.0, w + 4.0, ph + 4.0, th.accent, 1.0, 14.0, 2.0);
            }
            let shape = if t.is_recipe() { it.seen.or(it.tex) } else { it.tex };
            match shape {
                Some(tex) => ui.d.photo(tex.id, inside(pic.grow(-7.0), tex.w as f32, tex.h as f32), [0.0, 0.0, 1.0, 1.0], 5.0, 1.0),
                None if it.bad.is_some() => ui.d.icon(Icon::Alert, x + w / 2.0, y + ph / 2.0, 26.0, th.ink, 0.5),
                None => turning(ui, x + w / 2.0, y + ph / 2.0, 10.0, th.ink, now),
            }
            // two lines: the name, and what became of it
            let name = out.as_ref().map_or(files::name(&it.path), |o| rename(&o.names, &it.path, i as u32 + o.first, it.w, it.h) + &it.path.extension().map_or(String::new(), |e| format!(".{}", e.to_string_lossy())));
            ui.d.fit(&name, x + 2.0, y + ph + 13.0, w - 4.0, 11.5, 600, th.ink, 1.0);
            let bad = it.bad.as_ref().or(if let State::Failed(e) = &it.state { Some(e) } else { None });
            let line = match (&it.state, bad) {
                (_, Some(e)) => e.clone(),
                (State::Waiting, _) => "Waiting".into(),
                (State::Busy(v), _) => if *v >= 0.0 { format!("{:.0}%", v * 100.0) } else { "Working…".into() },
                _ if t == Tool::Private => it.found.as_ref().map_or("Looking…".into(), |f| f.words()),
                _ if t == Tool::Rename => files::name(&it.path),
                _ if it.w > 0 => format!("{} × {} · {}", it.w, it.h, files::size(it.bytes)),
                _ => files::size(it.bytes),
            };
            ui.d.fit(&line, x + 2.0, y + ph + 29.0, w - 4.0, 10.5, 400, if bad.is_some() { th.bad() } else { th.ink }, if bad.is_some() { 1.0 } else { INK2 });
            ui.zone(rect(x, y, w, h), act, "");
            match &it.state {
                State::Done(..) => tick(ui, x + 16.0, y + 16.0, 20.0, true, th.good),
                State::Busy(v) => {
                    ui.d.dot(x + 17.0, y + 17.0, 24.0, BLACK, 0.55);
                    if *v >= 0.0 { ui.d.arc(x + 17.0, y + 17.0, 8.0, 2.4, WHITE, 1.0, 0.0, v.max(0.02) * std::f32::consts::TAU) } else { turning(ui, x + 17.0, y + 17.0, 8.0, WHITE, now) }
                    continue;
                }
                State::Waiting => continue,
                _ => {}
            }
            let drop = Act::Do(Op::Remove(it.id));
            let (hc, kc) = ui.feel(drop);
            let a = hv.max(hc);
            let (cx, cy) = (x + w - 16.0, y + 16.0);
            ui.d.dot(cx, cy, 22.0 * kc, BLACK, 0.62 * a);
            ui.d.icon_k(Icon::Close, cx, cy, 12.0, kc, WHITE, a);
            ui.zone(rect(cx - 13.0, cy - 13.0, 26.0, 26.0), drop, "Remove");
        }
        if n > cols as usize * 2 {
            p.near(8.0);
            let r = p.row(28.0);
            let s = if all { "Show fewer".to_string() } else { format!("Show all {n}") };
            let w = soft_w(ui, false, &s);
            soft(ui, r.x, r.y + 14.0, w, None, &s, Act::Do(Op::More(0)), "");
        }
    }

    /// The chosen picture as it is and as it will be, side by side.
    fn preview(&mut self, ui: &mut Ui, p: &mut Pen, t: Tool) {
        let Some(b) = &self.big else { return };
        let Some(it) = self.items.iter().find(|i| i.id == b.id && !i.video) else { return };
        let (before, after) = (b.before.or(it.tex), b.after.or(it.seen).filter(|_| t.is_recipe()));
        let (real, making, bad) = (b.real.filter(|_| t.is_recipe()), b.making, b.bad.clone());
        let (name, bytes, w0, h0, found) = (files::name(&it.path), it.bytes, it.w, it.h, it.found.clone());
        let now = self.now;
        self.card(ui, p, 24.0, 14.0, |_, ui, p| {
            let th = ui.th;
            let r = p.row(18.0);
            let w = ui.d.text(if t == Tool::Private { "What this photo says" } else { "Before / After" }, r.x, r.y + 9.0, 14.0, 600, th.ink, 1.0);
            let n = ui.d.short(&name, r.w - w - 20.0, 11.5, 400).into_owned();
            ui.d.text_at(&n, r.right(), r.y + 9.0, 11.5, 400, th.ink, INK2, 1.0);
            if t == Tool::Private {
                let r = p.row(200.0);
                let pic = rect(r.x, r.y, r.w * 0.42, r.h);
                frame(ui, pic, before, None, now);
                let f = found.unwrap_or_default();
                let place = f.place.map(|(a, b)| format!("{a:.5}, {b:.5}"));
                let rows = [("Place (GPS)", place), ("Camera", f.camera), ("Taken", f.taken), ("Other notes", f.more.then(|| "Yes".to_string()))];
                for (i, (name, v)) in rows.into_iter().enumerate() {
                    let (x, y) = (pic.right() + 22.0, r.y + 24.0 + i as f32 * 42.0);
                    ui.d.text(name, x, y, 11.5, 400, th.ink, INK2);
                    let c = if v.is_some() { th.busy } else { th.ink };
                    ui.d.fit(v.as_deref().unwrap_or("Nothing"), x, y + 17.0, r.right() - x, 13.5, 600, c, if v.is_some() { 1.0 } else { INK2 });
                }
                return;
            }
            if let Some((_, _, size)) = real {
                let r = p.row(42.0);
                for (i, (name, v)) in [("Original size", files::size(bytes)), ("New size", files::size(size)), ("Saving", saved(bytes, size))].into_iter().enumerate() {
                    metric(ui, rect(r.x + i as f32 * r.w / 3.0, r.y, r.w / 3.0 - 8.0, r.h), name, &v);
                }
            } else {
                let r = p.row(42.0);
                let s = bad.clone().unwrap_or(if making { "Working out the size…".into() } else { String::new() });
                ui.d.fit(&s, r.x, r.y + 21.0, r.w, 12.5, 400, if bad.is_some() { th.bad() } else { th.ink }, if bad.is_some() { 1.0 } else { INK2 });
            }
            let r = p.row(252.0);
            let w = (r.w - 12.0) / 2.0;
            let size = |w: u32, h: u32| if w > 0 { format!("   {w} × {h}") } else { String::new() };
            for (i, (name, d, tex)) in [("Before", size(w0, h0), before), ("After", real.map_or(String::new(), |r| size(r.0, r.1)), after)].into_iter().enumerate() {
                let x = r.x + i as f32 * (w + 12.0);
                let n = ui.d.text(name, x, r.y + 8.0, 11.5, 600, th.ink, 1.0);
                ui.d.text(&d, x + n, r.y + 8.0, 11.5, 400, th.ink, INK2);
                frame(ui, rect(x, r.y + 22.0, w, r.h - 22.0), tex, bad.as_deref().filter(|_| i == 1), now);
            }
        });
    }

    fn results(&mut self, ui: &mut Ui, p: &mut Pen, t: Tool) {
        let list: Vec<(u32, String, Result<String, String>, u64, u64)> = self.shown().filter_map(|i| {
            let (r, after) = match &i.state { State::Done(n, a) => (Ok(n.clone()), *a), State::Failed(e) => (Err(e.clone()), 0), _ => return None };
            Some((i.id, files::name(&i.path), r, i.bytes, after))
        }).collect();
        if list.is_empty() || self.batch.is_some() {
            return;
        }
        let all = self.more & 2 == 2;
        self.card(ui, p, 24.0, 14.0, |_, ui, p| {
            let th = ui.th;
            let r = p.row(30.0);
            ui.d.text("Results", r.x, r.y + 15.0, 14.0, 600, th.ink, 1.0);
            let x = soft_right(ui, r.right(), r.y + 15.0, None, "Open Folder", Act::Do(Op::OpenFolder), "");
            soft_right(ui, x, r.y + 15.0, None, "Export Report", Act::Do(Op::ReportBatch), "Save this list as a table");
            let good = || list.iter().filter(|l| l.2.is_ok());
            let (a, b) = (good().map(|l| l.3).sum::<u64>(), good().map(|l| l.4).sum::<u64>());
            if !matches!(t, Tool::Rename | Tool::Private) && b > 0 {
                let r = p.row(42.0);
                for (i, (name, v)) in [("Original", files::size(a)), ("Final", files::size(b)), ("Saved", saved(a, b))].into_iter().enumerate() {
                    metric(ui, rect(r.x + i as f32 * r.w / 3.0, r.y, r.w / 3.0 - 8.0, r.h), name, &v);
                }
            }
            small(ui, p, &format!("{} saved · {} failed", good().count(), list.len() - good().count()));
            line(ui, p);
            for (id, name, res, before, after) in list.iter().take(if all { usize::MAX } else { 6 }) {
                let r = p.row(36.0);
                let cy = r.y + 18.0;
                let x = if res.is_ok() { soft_right(ui, r.right(), cy, None, "Show", Act::Do(Op::Show(*id)), SHOW) } else { r.right() };
                let s = if res.is_ok() && *after > 0 { format!("{} → {}", files::size(*before), files::size(*after)) } else { String::new() };
                let w = ui.d.num(&s, x - 4.0, cy, 11.5, 400, th.ink, INK2, 1.0);
                let max = x - w - r.x - 20.0;
                ui.d.fit(name, r.x, r.y + 9.0, max, 13.0, 500, th.ink, 1.0);
                match res {
                    Ok(n) => {
                        let s = if matches!(t, Tool::Rename | Tool::Private) || after >= before { n.clone() } else { format!("Saved {}", saved(*before, *after)) };
                        ui.d.fit(&s, r.x, r.y + 27.0, max, 11.5, 400, th.ink, INK2);
                    }
                    Err(e) => { ui.d.fit(e, r.x, r.y + 27.0, max, 11.5, 400, th.bad(), 1.0); }
                }
            }
            if list.len() > 6 {
                let r = p.row(28.0);
                let s = if all { "Show fewer".to_string() } else { format!("Show all {}", list.len()) };
                let w = soft_w(ui, false, &s);
                soft(ui, r.x, r.y + 14.0, w, None, &s, Act::Do(Op::More(1)), "");
            }
        });
    }

    /* ───────── what can be chosen ───────── */

    fn options(&mut self, ui: &mut Ui, p: &mut Pen, t: Tool) {
        match t {
            Tool::Private => small(ui, p, "Taken out: the place (GPS), the phone or camera and its settings, date and time, editing notes, and second pictures or clips inside. JPEG, PNG and WebP keep every pixel as it is; HEIC and other kinds are written anew in high quality. The originals still hold their data, so share the new copies."),
            Tool::Rename => self.names(ui, p),
            Tool::Convert => {
                self.out_rows(ui, p, t);
                small(ui, p, "PNG, TIFF and WebP preserve transparency. JPEG, BMP and HEIC use a white background. Image metadata is removed.");
            }
            Tool::Compress => {
                self.out_rows(ui, p, t);
                small(ui, p, "Auto preserves transparency as PNG. JPEG uses a white background. PNG is lossless; choose a smaller edge to reduce it further. Image metadata is removed.");
            }
            _ => {
                self.step_rows(ui, p, 0);
                line(ui, p);
                self.out_rows(ui, p, t);
            }
        }
    }
    fn out_rows(&mut self, ui: &mut Ui, p: &mut Pen, t: Tool) {
        let out = self.rec().out.clone();
        let mut v: Vec<(usize, &str)> = if t != Tool::Convert { vec![(0, "Same as original"), (1, "Auto")] } else { vec![] };
        v.extend(Format::all().iter().enumerate().map(|(i, f)| (i + 2, f.name())));
        self.pick_row(ui, p, if t == Tool::Convert { "Convert to" } else { "Output format" }, 0, Key::Format, &v);
        if out.format.is_none_or(Format::lossy) {
            self.slider(ui, p, 0, Key::Quality, if out.most > 0 { "Quality at most" } else { "Quality" }, &format!("{}%", out.quality));
        }
        if matches!(t, Tool::Convert | Tool::Compress) {
            self.step_rows(ui, p, 0);
        }
        self.pick_or_type(ui, p, "Largest file", 0, Key::Most, &LARGE, Key::MostKb, "No limit", "KB");
        if out.most > 0 {
            small(ui, p, &format!("WizLab looks for the best quality under {}. If that is not enough, the picture gets fewer pixels.", files::size(out.most)));
        }
    }
    /// What belongs to one step of a recipe; every tool with one step shows the same.
    fn step_rows(&mut self, ui: &mut Ui, p: &mut Pen, st: u8) {
        let Some(s) = self.rec().steps.get(st as usize).cloned() else { return };
        match s {
            Step::Resize(_) => self.pick_or_type(ui, p, "Longest edge", st, Key::Edge, &LONG, Key::EdgePx, "Any", "px"),
            Step::Social { to, .. } => {
                self.places(ui, p, st, to);
                self.segment_row(ui, p, "When the shape differs", st, Key::Fit, &[(0, "Fill the frame"), (1, "White edges"), (2, "Blurred edges")]);
            }
            Step::Crop { .. } => {
                let v: Vec<_> = RATIOS.iter().enumerate().map(|(i, r)| (i, r.0)).collect();
                self.segment_row(ui, p, "Aspect ratio", st, Key::Ratio, &v);
                self.segment_row(ui, p, "Crop position", st, Key::At, &[(0, "Top or left"), (1, "Center"), (2, "Bottom or right")]);
            }
            Step::Turn { .. } => {
                self.segment_row(ui, p, "Rotation", st, Key::Turns, &[(0, "None"), (1, "90°"), (2, "180°"), (3, "270°")]);
                self.toggle(ui, p, st, Key::MirrorX, "Flip horizontally");
                self.toggle(ui, p, st, Key::MirrorY, "Flip vertically");
            }
            Step::Mark(m) => {
                let th = ui.th;
                let r = p.row(32.0);
                ui.d.text("Words or logo", r.x, r.y + 16.0, 13.0, 400, th.ink, 1.0);
                let left = r.x + r.w * 0.3;
                if let Some(l) = &m.logo {
                    icon_button(ui, r.right() - 15.0, r.y + 16.0, Icon::Close, 13.0, Act::Do(Op::ClearLogo(st)), 0.8, "Use words instead");
                    let x = soft_right(ui, r.right() - 34.0, r.y + 16.0, None, "Change…", Act::Do(Op::PickLogo(st)), "");
                    ui.d.icon(Icon::Photo, left + 9.0, r.y + 16.0, 17.0, th.accent, 1.0);
                    ui.d.fit(&files::name(l), left + 25.0, r.y + 16.0, x - left - 30.0, 13.0, 500, th.ink, 1.0);
                } else {
                    let x = soft_right(ui, r.right(), r.y + 16.0, Some(Icon::Photo), "Use a logo…", Act::Do(Op::PickLogo(st)), "");
                    self.input_at(ui, rect(left, r.y, x - left, 32.0), st, Key::MarkText, "Your name or shop", "");
                }
                self.spots(ui, p, st, m.place);
                self.slider(ui, p, st, Key::MarkSize, "Size", &format!("{:.0}%", m.size * 100.0));
                self.slider(ui, p, st, Key::MarkStrength, "Strength", &format!("{:.0}%", m.strength * 100.0));
                if m.logo.is_none() {
                    self.segment_row(ui, p, "Colour", st, Key::MarkDark, &[(0, "White"), (1, "Black")]);
                }
            }
        }
    }
    /// Cards with the shape of every place where pictures are posted.
    fn places(&mut self, ui: &mut Ui, p: &mut Pen, st: u8, on: u8) {
        let th = ui.th;
        let cols = ((p.w + 10.0) / 146.0).floor().clamp(1.0, 6.0);
        let w = (p.w + 10.0) / cols - 10.0;
        let all = p.row((SOCIAL.len() as f32 / cols).ceil() * 74.0 - 10.0);
        for (i, s) in SOCIAL.iter().enumerate() {
            let r = rect(all.x + (i as f32 % cols) * (w + 10.0), all.y + (i as f32 / cols).floor() * 74.0, w, 64.0);
            let act = Act::Pick(st, Key::Place, i as u8);
            let (hv, _) = ui.feel(act);
            let is = i as u8 == on;
            option_box(ui, r, is, hv);
            let k = 30.0 / s.w.max(s.h) as f32;
            let (sw, sh) = (s.w as f32 * k, s.h as f32 * k);
            ui.d.ring(r.x + 23.0 - sw / 2.0, r.y + 32.0 - sh / 2.0, sw, sh, if is { th.accent } else { th.ink }, if is { 1.0 } else { 0.55 }, 3.0, 1.6);
            let (a, b) = s.name.split_once(' ').unwrap_or((s.name, "Video cover"));
            ui.d.fit(a, r.x + 44.0, r.y + 17.0, w - 48.0, 12.0, 600, th.ink, 1.0);
            ui.d.fit(b, r.x + 44.0, r.y + 32.5, w - 48.0, 11.0, 400, th.ink, 0.85);
            ui.d.num(&format!("{}×{}", s.w, s.h), r.x + 44.0, r.y + 47.5, 10.5, 400, th.ink, INK2, 0.0);
            ui.zone(r, act, "");
        }
    }
    fn spots(&mut self, ui: &mut Ui, p: &mut Pen, st: u8, on: u8) {
        let th = ui.th;
        let r = p.row(84.0);
        ui.d.text("Place", r.x, r.y + 42.0, 13.0, 400, th.ink, 1.0);
        let b = rect(r.x + r.w * 0.3, r.y, 138.0, 84.0);
        ui.d.fill(b, th.ink, th.f1, 12.0);
        for i in 0..9u8 {
            let c = rect(b.x + (i % 3) as f32 * 46.0, b.y + (i / 3) as f32 * 28.0, 46.0, 28.0);
            let act = Act::Pick(st, Key::MarkSpot, i);
            let (hv, k) = ui.feel(act);
            let (cx, cy) = c.mid();
            let w = if i == on { 26.0 } else { 7.0 + 5.0 * hv };
            ui.d.b(cx - w * k / 2.0, cy - 3.5, w * k, 7.0, if i == on { th.accent } else { th.ink }, if i == on { 1.0 } else { 0.4 }, 3.5);
            ui.zone(c, act, "");
        }
        let w = soft_w(ui, false, "Everywhere");
        chip(ui, rect(b.right() + 14.0, b.y + 27.0, w, 30.0), None, "Everywhere", Act::Pick(st, Key::MarkSpot, 9), "", on == 9);
    }
    fn names(&mut self, ui: &mut Ui, p: &mut Pen) {
        self.entry(ui, p, "New name", 0, Key::Names, "Same as original", "");
        small(ui, p, "{name} old name   ·   {n} {nn} {nnn} number   ·   {date} day   ·   {w} {h} size");
        self.count(ui, p, 0, Key::First, "First number");
    }

    /* ───────── recipes ───────── */

    /// Every recipe as a button, and one to make another.
    fn recipes(&mut self, ui: &mut Ui, p: &mut Pen) {
        self.rec();
        let names: Vec<String> = self.set.recipes.iter().map(|r| if r.name.trim().is_empty() { "Untitled".into() } else { r.name.clone() }).collect();
        let mut wide: Vec<f32> = names.iter().map(|n| soft_w(ui, false, n).min(p.w)).collect();
        wide.push(soft_w(ui, true, "New recipe"));
        let (mut at, mut x, mut y) = (vec![], 0.0, 0.0);
        for w in &wide {
            if x + w > p.w + 0.5 && x > 0.0 {
                (x, y) = (0.0, y + 38.0);
            }
            at.push((x, y));
            x += w + 8.0;
        }
        let r = p.row(y + 30.0);
        for (i, (x, y)) in at.iter().enumerate() {
            let b = rect(r.x + x, r.y + y, wide[i], 30.0);
            match names.get(i) {
                Some(n) => chip(ui, b, None, n, Act::Do(Op::Recipe(i as u8)), "", i == self.set.recipe),
                None => chip(ui, b, Some(Icon::Plus), "New recipe", Act::Do(Op::NewRecipe), "", false),
            }
        }
    }
    fn recipe_steps(&mut self, ui: &mut Ui, p: &mut Pen) {
        title(ui, p, "What this recipe does");
        let r = p.row(32.0);
        ui.d.text("Name", r.x, r.y + 16.0, 13.0, 400, ui.th.ink, 1.0);
        let x = soft_right(ui, r.right(), r.y + 16.0, Some(Icon::Bin), "Delete", Act::Do(Op::AskDropRecipe), "Delete this recipe");
        let left = r.x + r.w * 0.3;
        self.input_at(ui, rect(left, r.y, x - left, 32.0), 0, Key::RecipeName, "Name", "");

        let steps = self.rec().steps.clone();
        for (i, s) in steps.iter().enumerate() {
            let t = match s { Step::Resize(_) => Tool::Resize, Step::Social { .. } => Tool::Social, Step::Crop { .. } => Tool::Crop, Step::Turn { .. } => Tool::Turn, Step::Mark(_) => Tool::Mark };
            // a box within the card, as high as it was the last time
            let k = self.card_no;
            self.card_no += 1;
            if self.cards.len() <= k {
                self.cards.push(80.0);
            }
            let r = p.row(self.cards[k]);
            ui.d.fill(r, ui.th.ink, 0.045, 14.0);
            let mut q = Pen::new(r.x + 16.0, r.y + 14.0, r.w - 32.0, 14.0);
            let h = q.row(28.0);
            let th = ui.th;
            ui.d.num(&(i + 1).to_string(), h.x + 6.0, h.y + 14.0, 12.0, 700, th.ink, INK2, 0.5);
            tile(ui, h.x + 20.0, h.y, 28.0, t.about().icon, t.about().tile);
            ui.d.text(t.name(), h.x + 58.0, h.y + 14.0, 13.5, 600, th.ink, 1.0);
            icon_button(ui, h.right() - 13.0, h.y + 14.0, Icon::Close, 13.0, Act::Do(Op::DropStep(i as u8)), 0.8, "Take this step out");
            if i > 0 {
                icon_button(ui, h.right() - 45.0, h.y + 14.0, Icon::Up, 15.0, Act::Do(Op::LiftStep(i as u8)), 0.8, "Do this step earlier");
            }
            self.step_rows(ui, &mut q, i as u8);
            let h = q.y - r.y + 16.0;
            if (h - self.cards[k]).abs() > 0.5 {
                self.cards[k] = h;
                self.relay = true;
            }
            p.y = r.y + h;
        }

        let r = p.row(30.0);
        let w = ui.d.text("Add a step", r.x, r.y + 15.0, 13.0, 400, ui.th.ink, 1.0);
        let mut x = r.x + w + 14.0;
        for (i, (name, icon)) in [("Resize", Icon::Resize), ("Social size", Icon::Phone), ("Crop", Icon::CropTurn), ("Rotate", Icon::Turn), ("Watermark", Icon::Drop)].into_iter().enumerate() {
            let w = soft_w(ui, true, name);
            soft(ui, x, r.y + 15.0, w, Some(icon), name, Act::Do(Op::AddStep(i as u8)), "");
            x += w + 8.0;
        }
        line(ui, p);
        self.out_rows(ui, p, Tool::Recipes);
        line(ui, p);
        self.names(ui, p);
        line(ui, p);
        self.toggle(ui, p, 0, Key::AtOnce, "Start as soon as pictures are dropped on this page");
    }
    fn watched(&mut self, ui: &mut Ui, p: &mut Pen) {
        let th = ui.th;
        title(ui, p, "Watched folder");
        self.toggle(ui, p, 0, Key::Watching, "Use this recipe on every new picture in a folder");
        let r = p.row(30.0);
        let x = soft_right(ui, r.right(), r.y + 15.0, None, "Choose Folder…", Act::Do(Op::PickWatch), "");
        ui.d.icon(Icon::Folder, r.x + 9.0, r.y + 15.0, 18.0, th.accent, 1.0);
        let n = self.set.watch.as_ref().map_or("No folder chosen".to_string(), |w| w.display().to_string());
        let n = short_path(ui, &n, x - r.x - 40.0, 13.0);
        ui.d.text(&n, r.x + 28.0, r.y + 15.0, 13.0, 500, th.ink, if self.set.watch.is_some() { 1.0 } else { INK2 });
        let other = self.set.watching && self.set.watch_with != self.set.recipe;
        let s = if other { format!("This folder is in use by “{}”. Switching it on here moves it to this recipe.", self.set.recipes.get(self.set.watch_with).map_or("", |r| &r.name)) } else { "Works while WizLab is open. Pictures that are in the folder already are left alone.".into() };
        small(ui, p, &s);
    }

    /* ───────── image splitter ───────── */

    fn draw_split(&mut self, ui: &mut Ui) {
        let th = ui.th;
        let t = Tool::Split;
        let all = self.column(1400.0, 0.0);
        let right = 284.0;
        let mut p = Pen::new(all.x, all.y, all.w - right - 20.0, 18.0);
        let chosen = self.big.as_ref().and_then(|b| self.items.iter().find(|i| i.id == b.id && !i.video)).map(|i| (i.id, files::name(&i.path), i.w, i.h, i.tex));
        self.way_back(ui, &p);
        let r = p.row(46.0);
        let x = soft_right(ui, r.right(), r.y + 20.0, Some(Icon::Plus), "Open Image", Act::Do(Op::Add), "");
        ui.d.fit(t.name(), r.x, r.y + 12.0, x - r.x, 24.0, 600, th.ink, 1.0);
        ui.d.fit(chosen.as_ref().map_or(t.about().sub, |c| &c.1), r.x, r.y + 36.0, x - r.x, 12.5, 400, th.ink, INK2);
        self.pills(ui, &mut p);
        let pic = p.row((self.h - p.y - self.scroll - 18.0 - 52.0).max(300.0));
        pane(ui, pic, 18.0);
        let plan = chosen.as_ref().map(|c| (c.2, crate::work::slices(&self.set).plan(c.2.max(1))));
        if let Some((id, _, w, _, tex)) = &chosen {
            let tex = self.big.as_ref().and_then(|b| b.before).or(*tex);
            if let (Some(tex), Some((_, (at, tile)))) = (tex, &plan) {
                // with the strip that is added, when the last slide is filled up
                let whole = (at.last().copied().unwrap_or(0) + *tile as i64).max(*w as i64) as f32;
                let grown = whole / (*w).max(1) as f32;
                let q = inside(pic.grow(-26.0), tex.w as f32 * grown, tex.h as f32);
                ui.d.fill(q, th.ink, 0.1, 4.0);
                let shown = rect(q.x, q.y, q.w / grown, q.h);
                ui.d.photo(tex.id, shown, [0.0, 0.0, 1.0, 1.0], 4.0, 1.0);
                let k = shown.w / (*w).max(1) as f32;
                for (i, x) in at.iter().enumerate() {
                    let x = q.x + *x as f32 * k;
                    if i > 0 {
                        ui.d.b(x - 1.5, q.y, 3.0, q.h, BLACK, 0.3, 0.0);
                        ui.d.b(x - 0.75, q.y, 1.5, q.h, th.accent, 1.0, 0.0);
                    }
                    let s = (i + 1).to_string();
                    let w = ui.d.text.width(&s, 10.5, 600) + 14.0;
                    if *tile as f32 * k > w + 8.0 {
                        ui.d.b(x + 5.0, q.y + 7.0, w, 20.0, BLACK, 0.55, 10.0);
                        ui.d.text_at(&s, x + 5.0 + w / 2.0, q.y + 17.0, 10.5, 600, WHITE, 1.0, 0.5);
                    }
                }
                // the sides that fall away
                if !self.set.split.3 && let (Some(a), Some(b)) = (at.first(), at.last()) {
                    ui.d.b(q.x, q.y, *a as f32 * k, q.h, BLACK, 0.55, 0.0);
                    let end = q.x + (*b as f32 + *tile as f32) * k;
                    ui.d.b(end, q.y, (shown.right() - end).max(0.0), q.h, BLACK, 0.55, 0.0);
                }
            } else {
                turning(ui, pic.x + pic.w / 2.0, pic.y + pic.h / 2.0, 14.0, th.ink, self.now);
            }
            icon_button(ui, pic.right() - 22.0, pic.y + 22.0, Icon::Close, 14.0, Act::Do(Op::Remove(*id)), 0.8, "Remove this image");
        } else {
            let (cx, cy) = pic.mid();
            let over = self.mo.drop.v.clamp(0.0, 1.0);
            if over > 0.01 {
                ui.d.dashes(pic.grow(-8.0), th.accent, over, 14.0, 1.4);
            }
            ui.zone(pic, Act::Do(Op::Add), "");
            ui.d.icon(Icon::Split, cx, cy - 74.0, 56.0, th.accent, 1.0);
            ui.d.text_at("Drop your carousel image here", cx, cy - 18.0, 16.0, 600, th.ink, 1.0, 0.5);
            ui.d.text_at("PNG, JPEG, WebP, HEIC or TIFF", cx, cy + 6.0, 12.5, 400, th.ink, INK2, 0.5);
            let w = main_w(ui, "Choose Image");
            main_button(ui, rect(cx - w / 2.0, cy + 28.0, w, 38.0), Icon::Photo, "Choose Image", Act::Do(Op::Add), true, "");
            ui.d.text_at(if cfg!(target_os = "macos") { "or paste with ⌘V" } else { "or paste with Ctrl+V" }, cx, cy + 86.0, 11.5, 400, th.ink, INK3, 0.5);
        }
        p.near(12.0);
        let r = p.row(16.0);
        if let (Some(c), Some((_, (at, _)))) = (&chosen, &plan) {
            ui.d.text(&format!("{} × {} px   ·   {}", c.2, c.3, plural(at.len(), "slide")), r.x + 2.0, r.y + 8.0, 11.5, 400, th.ink, INK2);
        }

        let mut q = Pen::new(all.x + all.w - right, all.y, right, 18.0);
        self.card(ui, &mut q, 22.0, 16.0, |a, ui, p| {
            title(ui, p, "Slice settings");
            a.pick_row(ui, p, "Split by", 0, Key::SplitBy, &[(0, "Slide count"), (1, "Target width")]);
            if a.set.split.2 { a.count(ui, p, 0, Key::SplitWide, "Width (px)") } else { a.count(ui, p, 0, Key::SplitCount, "Slides") }
            a.segment_row(ui, p, "Edges", 0, Key::SplitPad, &[(0, "Pad"), (1, "Crop")]);
            if let (Some(c), Some((w, (at, tile)))) = (&chosen, &plan) {
                let r = p.row(72.0);
                ui.d.fill(r, ui.th.accent, 0.1, 12.0);
                ui.d.text(&format!("{tile} × {} px", c.3), r.x + 14.0, r.y + 19.0, 18.0, 600, ui.th.ink, 1.0);
                ui.d.text(&format!("per slide · {}", plural(at.len(), "file")), r.x + 14.0, r.y + 39.0, 11.5, 400, ui.th.ink, INK2);
                let total = at.len() as i64 * *tile as i64 - *w as i64;
                let s = if total > 0 { format!("Adds {total} px at the right edge.") } else if total < 0 { format!("Crops {} px across outer edges.", -total) } else { "Divides evenly.".into() };
                ui.d.fit(&s, r.x + 14.0, r.y + 55.0, r.w - 24.0, 11.5, 400, ui.th.ink, INK2);
            }
            line(ui, p);
            title(ui, p, "Export");
            a.pick_row(ui, p, "Format", 0, Key::SplitJpeg, &[(0, "PNG"), (1, "JPEG")]);
            a.save_to(ui, p);
            small(ui, p, "Slides are saved in a new folder, numbered in order.");
            a.own_button(ui, p, &plan.as_ref().map_or("Export Slides".into(), |p| if a.shown().count() > 1 { format!("Export {}", plural(a.shown().count(), "image")) } else { format!("Export {}", plural(p.1.0.len(), "Slide")) }));
        });
        p.y = p.y.max(q.y);
        self.finish(&p);
    }
    /// The button of a page without a bar below, with how far the work is and what came out of it.
    fn own_button(&mut self, ui: &mut Ui, p: &mut Pen, s: &str) {
        let th = ui.th;
        if let Some(b) = &self.batch {
            let r = p.row(6.0);
            bar(ui, r, self.progress(), th.accent, self.now);
            let (r, stop) = (p.row(38.0), b.halt.load(Relaxed));
            return main_button(ui, r, Icon::Stop, if stop { "Stopping…" } else { "Cancel" }, Act::Do(Op::Run), !stop, "");
        }
        if let Some((_, text, path)) = self.over.clone().filter(|o| o.0 == self.tool) {
            small(ui, p, &text);
            if path.is_some() {
                let r = p.row(30.0);
                chip(ui, r, Some(Icon::Folder), "Open Folder", Act::Do(Op::Reveal), "", false);
            }
        }
        let r = p.row(38.0);
        let ready = self.shown().next().is_some();
        main_button(ui, r, Icon::Save, s, Act::Do(Op::Run), ready, "");
    }
    /// The names of the files when there is more than one, to go from one to another.
    pub fn pills(&mut self, ui: &mut Ui, p: &mut Pen) {
        let list: Vec<(u32, String)> = self.shown().map(|i| (i.id, files::name(&i.path))).collect();
        if list.len() < 2 {
            return;
        }
        let th = ui.th;
        let on = self.big.as_ref().and_then(|b| list.iter().position(|l| l.0 == b.id)).unwrap_or(0);
        let r = p.row(28.0);
        let wide: Vec<f32> = list.iter().map(|l| ui.d.text.width(&l.1, 11.5, 500).min(150.0) + 18.0).collect();
        let room = r.w - 72.0;
        let fits = wide.iter().map(|w| w + 6.0).sum::<f32>() <= r.w;
        let mut from = 0;
        while !fits && from < on && wide[from..=on].iter().map(|w| w + 6.0).sum::<f32>() > room {
            from += 1;
        }
        let mut x = r.x;
        let end = if fits { r.right() + 6.0 } else { r.x + room };
        for i in from..list.len() {
            if x + wide[i] > end {
                break;
            }
            let act = Act::Do(Op::Choose(list[i].0));
            let (hv, _) = ui.feel(act);
            let b = rect(x, r.y, wide[i], 28.0);
            ui.d.fill(b, if i == on { th.accent } else { th.ink }, if i == on { 0.18 } else { mix(0.05, 0.1, hv) }, 9.0);
            ui.d.fit(&list[i].1, x + 9.0, r.y + 14.0, wide[i] - 16.0, 11.5, 500, th.ink, 1.0);
            ui.zone(b, act, "");
            x += wide[i] + 6.0;
        }
        if !fits {
            icon_button(ui, r.right() - 47.0, r.y + 14.0, Icon::Left, 15.0, Act::Do(Op::Next(false)), 0.9, "Previous");
            icon_button(ui, r.right() - 15.0, r.y + 14.0, Icon::Right, 15.0, Act::Do(Op::Next(true)), 0.9, "Next");
        }
    }

    /* ───────── videos ───────── */

    fn draw_clip(&mut self, ui: &mut Ui, t: Tool) {
        let gif = t == Tool::Gif;
        let about = t.about();
        let mut p = self.column(1140.0, 24.0);
        self.way_back(ui, &p);
        heading(ui, &mut p, about.name, about.sub, about.icon, about.tile);
        let any = self.shown().next().is_some();
        let made = self.big.as_ref().is_some_and(|b| b.gif.is_some()) || self.shown().any(|i| matches!(i.state, State::Done(..)));
        steps(ui, &mut p, if !any { 0 } else if made { 2 } else { 1 }, if gif { ["Choose video", "Trim & customise", "Preview & save"] } else { ["Choose video", "Trim & set the size", "Save your video"] });
        if !self.helpers.0 {
            self.missing(ui, &mut p, "ffmpeg");
        }
        if !any {
            self.drop_area(ui, &mut p, if gif { "Drop a video to make your first GIF" } else { "Drop a video to make it smaller" }, "MP4, MOV, M4V, MKV, WebM, AVI and other videos.", about.icon, "Choose video");
            let three = if gif {
                [(Icon::Scissors, "Keep the best part", "Choose any clip up to 30 seconds."), (Icon::Sliders, "Find the right size", "Balance detail, smoothness and file size."), (Icon::PlayBox, "See it before saving", "Preview the GIF and its size.")]
            } else {
                [(Icon::Scissors, "Keep the best part", "Trim the beginning and the end."), (Icon::Sliders, "Fit under a size", "16 MB suits WhatsApp. Other limits work too."), (Icon::PlayBox, "Plays everywhere", "The result is an MP4 for phones and computers.")]
            };
            let r = p.row(112.0);
            let w = (r.w - 36.0) / 3.0;
            for (i, (icon, a, b)) in three.into_iter().enumerate() {
                let c = rect(r.x + i as f32 * (w + 18.0), r.y, w, r.h);
                pane(ui, c, 18.0);
                let th = ui.th;
                ui.d.icon(icon, c.x + 31.0, c.y + 29.0, 20.0, th.accent, 1.0);
                ui.d.fit(a, c.x + 22.0, c.y + 57.0, w - 36.0, 13.0, 600, th.ink, 1.0);
                for (k, l) in ui.wrap(b, w - 36.0, 11.5, 400).iter().take(2).enumerate() {
                    ui.d.text(l, c.x + 22.0, c.y + 76.0 + k as f32 * 15.0, 11.5, 400, th.ink, INK2);
                }
            }
        } else {
            let side = 292.0;
            let mut q = Pen::new(p.x, p.row(0.0).y, p.w - side - 20.0, 20.0);
            let mut s = Pen::new(p.x + p.w - side, q.y, side, 20.0);
            self.card(ui, &mut q, 22.0, 16.0, |a, ui, p| a.clip_view(ui, p, gif));
            self.card(ui, &mut s, 22.0, 16.0, |a, ui, p| a.clip_settings(ui, p, gif));
            p.y = q.y.max(s.y);
            if !gif || self.shown().count() > 1 {
                self.results(ui, &mut p, t);
            }
        }
        signed(ui, &mut p, Icon::Lock, &if gif { format!("Processed on {HERE} · GIFs have no audio") } else { format!("Processed on {HERE} · The original video is never changed") });
        self.finish(&p);
    }
    fn clip_view(&mut self, ui: &mut Ui, p: &mut Pen, gif: bool) {
        let th = ui.th;
        let Some(b) = &self.big else {
            let bad = self.shown().find_map(|i| i.bad.clone().map(|e| (i.id, e)));
            let r = p.row(300.0);
            match bad {
                Some((id, e)) => {
                    ui.d.icon(Icon::Alert, r.x + r.w / 2.0, r.y + 110.0, 34.0, th.bad(), 1.0);
                    let e = ui.d.short(&e, r.w - 20.0, 13.0, 500).into_owned();
                    ui.d.text_at(&e, r.x + r.w / 2.0, r.y + 148.0, 13.0, 500, th.ink, 1.0, 0.5);
                    let w = soft_w(ui, false, "Remove");
                    soft(ui, r.x + (r.w - w) / 2.0, r.y + 184.0, w, None, "Remove", Act::Do(Op::Remove(id)), "");
                }
                None => turning(ui, r.x + r.w / 2.0, r.y + 150.0, 14.0, th.ink, self.now),
            }
            return;
        };
        let Some(it) = self.items.iter().find(|i| i.id == b.id) else { return };
        let Some(v) = it.clip.clone() else { return };
        let (id, name, bytes) = (it.id, files::name(&it.path), it.bytes);
        let picture = if b.show { b.gif.as_ref().map(|g| g.tex) } else { None }.or(b.before).or(it.tex);
        let (making, strip, head) = (b.making, b.strip.clone(), b.head);
        let play = b.gif.as_ref().filter(|_| b.show).map(|g| (g.size, g.tex.w, g.tex.h));

        let r = p.row(36.0);
        icon_button(ui, r.right() - 15.0, r.y + 18.0, Icon::Close, 14.0, Act::Do(Op::Remove(id)), 0.8, "Remove this video");
        let x = soft_right(ui, r.right() - 36.0, r.y + 18.0, Some(Icon::Plus), "Add", Act::Do(Op::Add), "Add another video");
        ui.d.fit(&name, r.x, r.y + 9.0, x - r.x, 14.0, 600, th.ink, 1.0);
        ui.d.text(&format!("{} × {} · {:.1}s · {}", v.w, v.h, v.secs, files::size(bytes)), r.x, r.y + 28.0, 11.5, 400, th.ink, INK2);
        self.pills(ui, p);
        if gif {
            self.segment_row(ui, p, "", 0, Key::ShowGif, &[(0, "Original video"), (1, "GIF preview")]);
        }
        let room = p.row((self.h - 54.0 - 462.0).clamp(220.0, 440.0));
        ui.d.fill(room, BLACK, 0.9, 14.0);
        if let Some(t) = picture {
            ui.d.photo(t.id, inside(room.grow(-10.0), t.w as f32, t.h as f32), [0.0, 0.0, 1.0, 1.0], 6.0, 1.0);
        }
        if making {
            ui.d.dot(room.x + room.w / 2.0, room.y + room.h / 2.0, 46.0, BLACK, 0.6);
            turning(ui, room.x + room.w / 2.0, room.y + room.h / 2.0, 14.0, WHITE, self.now);
        }

        // the film, with the part that is kept between two handles
        let Some((from, to, secs)) = self.cut_now() else { return };
        let all = p.row(46.0);
        let r = rect(all.x + 12.0, all.y, all.w - 24.0, all.h);
        ui.zone(r, Act::TrimAll, "");
        let each = r.w / strip.len().max(1) as f32;
        ui.d.fill(r, th.ink, 0.12, 8.0);
        for (i, t) in strip.iter().enumerate() {
            if let Some(t) = t {
                // every cell is filled; what sticks out is left away
                let (ca, ta) = (each / r.h, t.w as f32 / t.h.max(1) as f32);
                let uv = if ta > ca { let w = ca / ta; [(1.0 - w) / 2.0, 0.0, w, 1.0] } else { let h = ta / ca; [0.0, (1.0 - h) / 2.0, 1.0, h] };
                ui.d.photo(t.id, rect(r.x + i as f32 * each, r.y, each + 0.5, r.h), uv, 0.0, 1.0);
            }
        }
        let x = |t: f64| r.x + (t / secs.max(0.01)) as f32 * r.w;
        let (a, z) = (x(from), x(to));
        ui.d.b(r.x, r.y, a - r.x, r.h, th.bg, 0.74, 0.0);
        ui.d.b(z, r.y, r.right() - z, r.h, th.bg, 0.74, 0.0);
        ui.d.ring(a - 1.0, r.y - 2.0, z - a + 2.0, r.h + 4.0, th.accent, 1.0, 6.0, 3.0);
        ui.d.b(x(head) - 1.0, r.y - 4.0, 2.0, r.h + 8.0, WHITE, 1.0, 1.0);
        for (at, act, left) in [(a, Act::TrimFrom, true), (z, Act::TrimTo, false)] {
            let (hv, _) = ui.feel(act);
            let h = rect(if left { at - 12.0 } else { at }, r.y - 2.0, 12.0, r.h + 4.0);
            ui.d.fill(h, blend(th.accent, WHITE, 0.25 * hv), 1.0, 5.0);
            ui.d.b(h.x + 5.0, h.y + 17.0, 2.0, h.h - 34.0, th.on, 1.0, 1.0);
            ui.zone(h.grow(6.0), act, "");
        }
        let r = p.row(16.0);
        ui.d.text(&format!("Clip: {} – {}", clock(from), clock(to)), r.x, r.y + 8.0, 11.5, 400, th.ink, INK2);
        let s = match play {
            Some((size, w, h)) => format!("{}About {} · {w} × {h}", if to - from > 6.05 { "First 6 seconds · " } else { "" }, files::size(size)),
            None => format!("{:.1} s of {:.1} s", to - from, secs),
        };
        ui.d.num(&s, r.right(), r.y + 8.0, 11.5, 400, th.ink, INK2, 1.0);
    }
    fn clip_settings(&mut self, ui: &mut Ui, p: &mut Pen, gif: bool) {
        let th = ui.th;
        let r = p.row(18.0);
        ui.d.icon(Icon::Sliders, r.x + 8.0, r.y + 9.0, 17.0, th.ink, 1.0);
        ui.d.text("Clip settings", r.x + 24.0, r.y + 9.0, 14.0, 600, th.ink, 1.0);
        if let Some((a, b, _)) = self.cut_now() {
            let r = p.row(16.0);
            ui.d.text("Trim", r.x, r.y + 8.0, 13.0, 600, th.ink, 1.0);
            ui.d.num(&format!("{:.1} seconds", b - a), r.right(), r.y + 8.0, 11.5, 600, th.accent, 1.0, 1.0);
            for (name, k) in [("Start", Key::CutFrom), ("End", Key::CutTo)] {
                p.near(10.0);
                let r = p.row(28.0);
                ui.d.text(name, r.x, r.y + 14.0, 12.0, 400, th.ink, INK2);
                self.input_at(ui, rect(r.right() - 96.0, r.y, 96.0, 28.0), 0, k, "", "sec");
                p.near(4.0);
                self.slider(ui, p, 0, k, "", "");
            }
            if gif {
                small(ui, p, "Up to 30 seconds per GIF. Shorter clips make smaller files.");
            }
            line(ui, p);
        }
        if gif {
            let r = p.row(16.0);
            ui.d.text("Quality preset", r.x, r.y + 8.0, 13.0, 600, th.ink, 1.0);
            p.near(10.0);
            self.segment_row(ui, p, "", 0, Key::Preset, &PRESETS.iter().enumerate().map(|(i, v)| (i, v.0)).collect::<Vec<_>>());
            let e: Vec<String> = GIF_EDGES.iter().map(|e| format!("{e} px")).collect();
            self.pick_row(ui, p, "Longest edge", 0, Key::GifEdge, &e.iter().enumerate().map(|(i, s)| (i, s.as_str())).collect::<Vec<_>>());
            p.near(10.0);
            let e: Vec<String> = GIF_FPS.iter().map(|e| format!("{e} FPS")).collect();
            self.pick_row(ui, p, "Frame rate", 0, Key::GifFps, &e.iter().enumerate().map(|(i, s)| (i, s.as_str())).collect::<Vec<_>>());
            self.toggle(ui, p, 0, Key::GifForever, "Loop forever");
        } else {
            self.pick_row(ui, p, "Largest file", 0, Key::VidMost, &[(0, "Any size"), (1, "8 MB"), (2, "16 MB"), (3, "25 MB"), (4, "64 MB")]);
            p.near(10.0);
            let r = p.row(30.0);
            ui.d.text("Another limit", r.x, r.y + 15.0, 13.0, 400, th.ink, 1.0);
            self.input_at(ui, rect(r.right() - 96.0, r.y, 96.0, 30.0), 0, Key::VidMb, "None", "MB");
            if self.set.video.0 == 0 {
                self.slider(ui, p, 0, Key::VidQuality, "Quality", &format!("{:.0}%", self.set.video.3 * 100.0));
            } else {
                small(ui, p, &format!("The video is made to fit under {}. 16 MB suits WhatsApp.", files::size(self.set.video.0)));
            }
            self.pick_row(ui, p, "Longest edge", 0, Key::VidEdge, &[(0, "Original size"), (1, "1920 px"), (2, "1280 px"), (3, "960 px"), (4, "640 px")]);
            self.toggle(ui, p, 0, Key::VidSound, "Keep the sound");
        }
        line(ui, p);
        self.save_to(ui, p);
    }
    /// A helper program is not there.
    pub fn missing(&mut self, ui: &mut Ui, p: &mut Pen, what: &str) {
        let s = if cfg!(target_os = "macos") { format!("{what} is not on this Mac yet. Open Terminal and run: brew install {}", if what == "yt-dlp" { "yt-dlp ffmpeg" } else { "ffmpeg" }) } else { format!("{what} is missing. Install WizLab again.") };
        self.card(ui, p, 20.0, 8.0, |_, ui, p| {
            let th = ui.th;
            let r = p.row(18.0);
            ui.d.icon(Icon::Alert, r.x + 9.0, r.y + 9.0, 18.0, th.bad(), 1.0);
            ui.d.text("One thing is missing", r.x + 27.0, r.y + 9.0, 13.5, 600, th.ink, 1.0);
            small(ui, p, &s);
        });
    }

    /* ───────── media downloader ───────── */

    fn draw_download(&mut self, ui: &mut Ui) {
        let about = Tool::Download.about();
        let mut p = self.column(820.0, 26.0);
        self.way_back(ui, &p);
        heading(ui, &mut p, about.name, about.sub, about.icon, about.tile);
        let r = p.row(18.0);
        let mut x = r.x;
        for (i, (icon, s)) in [(Icon::PlayBox, "YouTube"), (Icon::Note, "TikTok"), (Icon::People, "Facebook"), (Icon::Photo, "Instagram"), (Icon::Pin, "Pinterest"), (Icon::Link, "X, Vimeo and over a thousand more")].into_iter().enumerate() {
            let th = ui.th;
            if i > 0 {
                ui.d.text("·", x, r.y + 9.0, 12.0, 400, th.ink, INK3);
                x += 11.0;
            }
            ui.d.icon(icon, x + 7.0, r.y + 9.0, 15.0, th.ink, INK2);
            x += 20.0;
            x += ui.d.fit(s, x, r.y + 9.0, r.right() - x, 11.5, 500, th.ink, INK2) + 9.0;
        }
        if !self.helpers.1 {
            self.missing(ui, &mut p, "yt-dlp");
        } else if !self.helpers.0 {
            self.missing(ui, &mut p, "ffmpeg");
        }

        self.card(ui, &mut p, 26.0, 20.0, |a, ui, p| {
            let th = ui.th;
            let r = p.row(18.0);
            ui.d.icon(Icon::Link, r.x + 8.0, r.y + 9.0, 17.0, th.ink, 1.0);
            ui.d.text("Add your links", r.x + 24.0, r.y + 9.0, 14.0, 600, th.ink, 1.0);
            p.near(14.0);
            let r = p.row(42.0);
            let w = soft_w(ui, true, "Paste");
            let x = r.right() - w;
            chip(ui, rect(x, r.y + 3.0, w, 36.0), Some(Icon::Paste), "Paste", Act::Do(Op::Paste), "", false);
            a.input_at(ui, rect(r.x, r.y, x - r.x - 10.0, 42.0), 0, Key::Links, "Paste a link, or many at once…", "");
            p.near(10.0);
            small(ui, p, "Works with public videos. Protected (DRM) videos and ones that need an account cannot be downloaded. Save only what you may use.");
            a.queue(ui, p);
            line(ui, p);
            title(ui, p, "Choose your format");
            p.near(14.0);
            let r = p.row(76.0);
            let w = (r.w - 14.0) / 2.0;
            a.format_card(ui, rect(r.x, r.y, w, r.h), false);
            a.format_card(ui, rect(r.x + w + 14.0, r.y, w, r.h), true);
            if !a.set.how.kind.sound() {
                a.pick_row(ui, p, "Best picture up to", 0, Key::Lines, &[(0, "The best there is"), (1, "4K"), (2, "1440p"), (3, "1080p"), (4, "720p"), (5, "480p")]);
                p.near(12.0);
                a.pick_row(ui, p, "Subtitles", 0, Key::Subs, &[(0, "Off"), (1, "Malay"), (2, "English"), (3, "Malay and English")]);
            }
            p.near(14.0);
            a.toggle(ui, p, 0, Key::Playlist, "Download every video of a playlist");
            p.near(12.0);
            a.toggle(ui, p, 0, Key::Part, "Download only a part");
            if a.set.how.part.is_some() {
                p.near(12.0);
                let r = p.row(32.0);
                ui.d.fit("From and to, in every link", r.x, r.y + 16.0, r.w - 250.0, 13.0, 400, th.ink, 1.0);
                a.input_at(ui, rect(r.right() - 230.0, r.y, 106.0, 32.0), 0, Key::PartFrom, "0:00", "from");
                a.input_at(ui, rect(r.right() - 106.0, r.y, 106.0, 32.0), 0, Key::PartTo, "0:30", "to");
            }
            line(ui, p);
            a.save_to(ui, p);
        });

        signed(ui, &mut p, Icon::Lock, &format!("Saved directly to {HERE}."));
        self.finish(&p);
    }
    /// The links that wait, and how far each of them is.
    fn queue(&mut self, ui: &mut Ui, p: &mut Pen) {
        let th = ui.th;
        let (n, all, now) = (self.links.len(), self.more & 4 == 4, self.now);
        // the ones that are being worked on come into view by themselves
        let first = self.links.iter().position(|l| matches!(l.state, State::Busy(_))).unwrap_or(0);
        let from = if all { 0 } else { first.min(n.saturating_sub(5)) };
        for l in self.links.iter().skip(from).take(if all { usize::MAX } else { 5 }) {
            p.near(8.0);
            let r = p.row(54.0);
            if r.y > self.h || r.bottom() < 0.0 {
                continue;
            }
            ui.d.fill(r, th.ink, 0.05, 12.0);
            let (cx, cy) = (r.x + 24.0, r.y + 27.0);
            match &l.state {
                State::Done(..) => tick(ui, cx, cy, 20.0, true, th.good),
                State::Failed(_) => ui.d.icon(Icon::Alert, cx, cy, 21.0, th.bad(), 1.0),
                State::Busy(v) if *v >= 0.0 => {
                    ui.d.arc(cx, cy, 10.0, 2.6, th.ink, 0.15, 0.0, std::f32::consts::TAU);
                    ui.d.arc(cx, cy, 10.0, 2.6, th.accent, 1.0, 0.0, v.max(0.02) * std::f32::consts::TAU);
                }
                State::Busy(_) => turning(ui, cx, cy, 10.0, th.accent, now),
                _ => ui.d.icon(Icon::Link, cx, cy, 18.0, th.ink, INK2),
            }
            let title = if l.title.is_empty() { l.url.trim_start_matches("https://").trim_start_matches("www.") } else { &l.title };
            let place = l.place.map_or(String::new(), |p| format!("{} of {} · ", p.0, p.1));
            let (line, bad) = match &l.state {
                State::Failed(e) => (e.clone(), true),
                State::Done(n, size) => (format!("{n} · {}", files::size(*size)), false),
                State::Waiting => ("Waiting".into(), false),
                State::Busy(v) => (place + &if !l.busy.is_empty() { l.busy.to_string() } else if *v >= 0.0 { format!("{:.0}%", v * 100.0) } else { "Looking at the page…".into() }, false),
                State::Idle => ("Ready".into(), false),
            };
            let line = if l.note.is_empty() { line } else { format!("{line} · {}", l.note) };
            let mut right = r.right() - 8.0;
            if !matches!(l.state, State::Busy(_) | State::Waiting) {
                icon_button(ui, right - 15.0, cy, Icon::Close, 13.0, Act::Do(Op::Remove(l.id)), 0.75, "Take off the list");
                right -= 32.0;
                if !l.out.is_empty() {
                    icon_button(ui, right - 15.0, cy, Icon::Folder, 16.0, Act::Do(Op::Show(l.id)), 0.9, SHOW);
                    right -= 32.0;
                }
            }
            ui.d.fit(title, r.x + 46.0, r.y + 19.0, right - r.x - 52.0, 13.0, 600, th.ink, 1.0);
            ui.d.fit(&line, r.x + 46.0, r.y + 37.0, right - r.x - 52.0, 11.5, 400, if bad { th.bad() } else { th.ink }, if bad { 1.0 } else { INK2 });
        }
        if n > 5 {
            p.near(8.0);
            let r = p.row(28.0);
            let s = if all { "Show fewer".to_string() } else { format!("Show all {n}") };
            let w = soft_w(ui, false, &s);
            soft(ui, r.x, r.y + 14.0, w, None, &s, Act::Do(Op::More(2)), "");
        }
    }
    /// Video or sound: a click picks it, and its list picks the kind of file.
    fn format_card(&mut self, ui: &mut Ui, r: Rect, sound: bool) {
        let th = ui.th;
        let on = self.set.how.kind.sound() == sound;
        let act = Act::Do(Op::Sound(sound));
        let (hv, _) = ui.feel(act);
        option_box(ui, r, on, hv);
        ui.zone(r, act, "");
        let cy = r.y + r.h / 2.0;
        tick(ui, r.right() - 24.0, cy, 18.0, on, th.accent);
        let names: Vec<(usize, &str)> = download::Kind::ALL.iter().enumerate().filter(|k| k.1.sound() == sound).map(|(i, k)| (i, k.name())).collect();
        let x = self.popup(ui, r.right() - 44.0, cy, 100.0, 0, if sound { Key::SoundKind } else { Key::VideoKind }, &names);
        ui.d.icon(if sound { Icon::Wave } else { Icon::PlayBox }, r.x + 32.0, cy, 27.0, th.accent, 1.0);
        ui.d.text(if sound { "Audio" } else { "Video" }, r.x + 56.0, cy - 9.0, 14.0, 600, th.ink, 1.0);
        let k = if sound { self.set.kinds.1 } else { self.set.kinds.0 };
        ui.d.fit(k.about(), r.x + 56.0, cy + 10.0, x - r.x - 64.0, 11.5, 400, th.ink, INK2);
    }

    /* ───────── QR code ───────── */

    fn draw_qr(&mut self, ui: &mut Ui) {
        let about = Tool::Qr.about();
        let mut p = self.column(1020.0, 24.0);
        self.way_back(ui, &p);
        heading(ui, &mut p, about.name, about.sub, about.icon, about.tile);
        let side = 330.0;
        let mut q = Pen::new(p.x, p.row(0.0).y, p.w - side - 20.0, 20.0);
        let mut s = Pen::new(p.x + p.w - side, q.y, side, 20.0);
        self.card(ui, &mut q, 22.0, 14.0, |a, ui, p| {
            let th = ui.th;
            let side = (a.h - 54.0 - 300.0).clamp(240.0, 440.0).min(p.w);
            let r = p.row(side);
            let r = rect(r.x + (r.w - side) / 2.0, r.y, side, side);
            if let Some(t) = a.qr {
                ui.d.fill(r, WHITE, 1.0, 24.0);
                ui.d.ring(r.x, r.y, side, side, BLACK, 0.08, 24.0, 1.0);
                ui.d.photo(t.id, r.grow(-8.0), [0.0, 0.0, 1.0, 1.0], 16.0, 1.0);
            } else {
                ui.d.fill(r, th.accent, 0.05, 24.0);
                ui.d.dashes(r, th.accent, 0.4, 24.0, 1.2);
                let (cx, cy) = r.mid();
                ui.d.icon(Icon::Qr, cx, cy - 30.0, 58.0, th.accent, 1.0);
                let text = a.qr_bad.clone().unwrap_or("One moment…".into());
                for (i, l) in ui.wrap(&text, side - 40.0, 13.0, 500).iter().enumerate() {
                    ui.d.text_at(l, cx, cy + 26.0 + i as f32 * 19.0, 13.0, 500, th.ink, 0.9, 0.5);
                }
            }
            small(ui, p, "Every code is read back before it is shown, so what you see can be scanned. It is saved as a PNG of 1200 px.");
        });
        self.card(ui, &mut s, 22.0, 16.0, |a, ui, p| a.qr_settings(ui, p));
        p.y = q.y.max(s.y);
        signed(ui, &mut p, Icon::Lock, &format!("Made on {HERE}. What you type is never sent anywhere."));
        self.finish(&p);
    }
    fn qr_settings(&mut self, ui: &mut Ui, p: &mut Pen) {
        let th = ui.th;
        title(ui, p, "What the code opens");
        self.segment_row(ui, p, "", 0, Key::QrKind, &[(0, "Link"), (1, "WiFi"), (2, "WhatsApp")]);
        match self.set.qr.kind {
            0 => self.entry(ui, p, "Link", 0, Key::QrLink, "yourshop.com", ""),
            1 => {
                self.entry(ui, p, "Name of the network", 0, Key::QrWifi, "My WiFi", "");
                self.entry(ui, p, "Password", 0, Key::QrPass, "Empty if the network is open", "");
                self.toggle(ui, p, 0, Key::QrHidden, "Hidden network");
                small(ui, p, "Anyone who scans the code can join. The password is not kept when WizLab closes.");
            }
            _ => {
                self.entry(ui, p, "Phone number", 0, Key::QrPhone, "012-345 6789", "");
                self.entry(ui, p, "Message", 0, Key::QrMessage, "Hi! I would like to order…", "");
                small(ui, p, "A number that begins with 0 is taken as Malaysian. For others begin with + and the country.");
            }
        }
        line(ui, p);
        title(ui, p, "Logo in the middle");
        let r = p.row(30.0);
        if let Some(l) = self.set.qr.logo.clone() {
            icon_button(ui, r.right() - 13.0, r.y + 15.0, Icon::Close, 13.0, Act::Do(Op::ClearQrLogo), 0.8, "Without a logo");
            let x = soft_right(ui, r.right() - 32.0, r.y + 15.0, None, "Change…", Act::Do(Op::PickQrLogo), "");
            ui.d.icon(Icon::Photo, r.x + 9.0, r.y + 15.0, 17.0, th.accent, 1.0);
            ui.d.fit(&files::name(&l), r.x + 25.0, r.y + 15.0, x - r.x - 30.0, 13.0, 500, th.ink, 1.0);
        } else {
            let w = soft_w(ui, true, "Choose a logo…");
            soft(ui, r.x, r.y + 15.0, w, Some(Icon::Photo), "Choose a logo…", Act::Do(Op::PickQrLogo), "");
        }
        line(ui, p);
        let r = p.row(34.0);
        ui.d.text("Colour", r.x, r.y + 17.0, 13.0, 400, th.ink, 1.0);
        for (i, (name, c)) in INKS.iter().enumerate() {
            let act = Act::Pick(0, Key::QrInk, i as u8);
            let (hv, k) = ui.feel(act);
            let (x, y) = (r.right() - 16.0 - (INKS.len() - 1 - i) as f32 * 37.0, r.y + 17.0);
            if self.set.qr.ink as usize == i {
                ui.d.ring(x - 15.0, y - 15.0, 30.0, 30.0, th.accent, 1.0, 15.0, 2.0);
            }
            ui.d.dot(x, y, (21.0 + hv * 2.0) * k, c.map(|v| v as f32 / 255.0), 1.0);
            ui.d.ring(x - 11.0, y - 11.0, 22.0, 22.0, th.ink, 0.25, 11.0, 1.0);
            ui.zone(rect(x - 18.0, y - 17.0, 36.0, 34.0), act, name);
        }
        self.segment_row(ui, p, "Shape", 0, Key::QrRound, &[(0, "Squares"), (1, "Dots")]);
    }
}

/* ───────── small things ───────── */

fn metric(ui: &mut Ui, r: Rect, name: &str, v: &str) {
    ui.d.fit(name, r.x, r.y + 8.0, r.w, 11.5, 400, ui.th.ink, INK2);
    ui.d.num(v, r.x, r.y + 30.0, 17.0, 600, ui.th.ink, 1.0, 0.0);
}
/// One of several boxes to choose from.
fn option_box(ui: &mut Ui, r: Rect, on: bool, hv: f32) {
    let th = ui.th;
    ui.d.fill(r, if on { th.accent } else { th.ink }, if on { 0.1 } else { mix(0.035, 0.07, hv) }, 14.0);
    ui.d.ring(r.x, r.y, r.w, r.h, if on { th.accent } else { th.ink }, if on { 0.75 } else { 0.1 }, 14.0, if on { 1.5 } else { 1.0 });
}
/// A picture in its place, or what keeps it from being there.
pub fn frame(ui: &mut Ui, r: Rect, tex: Option<Tex>, bad: Option<&str>, now: f64) {
    let th = ui.th;
    ui.d.fill(r, th.ink, 0.045, 12.0);
    match (tex, bad) {
        (_, Some(_)) => ui.d.icon(Icon::Alert, r.x + r.w / 2.0, r.y + r.h / 2.0, 28.0, th.bad(), 1.0),
        (Some(t), _) => ui.d.photo(t.id, inside(r.grow(-8.0), t.w as f32, t.h as f32), [0.0, 0.0, 1.0, 1.0], 6.0, 1.0),
        _ => turning(ui, r.x + r.w / 2.0, r.y + r.h / 2.0, 12.0, th.ink, now),
    }
}
/// Something is going on, and nobody knows how long it takes.
pub fn turning(ui: &mut Ui, x: f32, y: f32, r: f32, c: Rgb, now: f64) {
    let a = (now * 1.1 % 1.0) as f32 * std::f32::consts::TAU;
    ui.d.arc(x, y, r, r * 0.24, c, 0.8, a, a + 4.3);
}
