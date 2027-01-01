//! The parts every screen is made of: springs, things that can be pressed, and text fields.

use crate::app::Act;
use crate::gfx::*;
use std::collections::HashMap;

/* ───────── motion ───────── */

#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub v: f32,
    pub to: f32,
    pub d: f32,
    k: f32,
    c: f32,
}
impl Spring {
    /// `k` is how strong it pulls, `z` how soon it settles (1 = without swinging past).
    pub fn new(v: f32, k: f32, z: f32) -> Spring {
        Spring { v, to: v, d: 0.0, k, c: 2.0 * k.sqrt() * z }
    }
    pub fn set(&mut self, v: f32) {
        (self.v, self.to, self.d) = (v, v, 0.0);
    }
    pub fn still(&self) -> bool {
        self.v == self.to && self.d == 0.0
    }
    /// Moves on by `dt` seconds. True while it is moving.
    pub fn step(&mut self, dt: f32, calm: bool) -> bool {
        if self.still() {
            return false;
        }
        if calm {
            self.set(self.to);
            return true;
        }
        let n = (dt / 0.004).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as u32 {
            self.d += ((self.to - self.v) * self.k - self.d * self.c) * h;
            self.v += self.d * h;
        }
        if (self.to - self.v).abs() < 6e-4 * self.to.abs().max(1.0) && self.d.abs() < 0.02 {
            self.set(self.to);
        }
        true
    }
}

/* ───────── things that can be pressed ───────── */

pub struct Zone {
    pub r: Rect,
    pub act: Act,
    pub tip: &'static str,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Cursor {
    #[default]
    Arrow,
    Hand,
    Sideways,
    Text,
}

struct Touch {
    hover: f32,
    press: Spring,
}

pub struct Ui {
    pub d: Draw,
    pub th: Theme,
    pub zones: Vec<Zone>,
    pub at: (f32, f32),
    pub hot: Option<Act>,
    /// what the pressed button went down on
    pub held: Option<Act>,
    touch: HashMap<Act, Touch>,
    pub calm: bool,
}

impl Ui {
    pub fn new(dpr: f32, bundled: bool) -> Ui {
        Ui { d: Draw::new(dpr, bundled), th: Theme::at(0.0, false, 0), zones: vec![], at: (-1e3, -1e3), hot: None, held: None, touch: HashMap::new(), calm: false }
    }
    pub fn zone(&mut self, r: Rect, act: Act, tip: &'static str) {
        self.zones.push(Zone { r, act, tip });
    }
    pub fn zone_at(&self, x: f32, y: f32) -> Option<&Zone> {
        self.zones.iter().rev().find(|z| z.r.has(x, y))
    }
    /// How warm a control is from the pointer (0..1), and its size while pressed.
    pub fn feel(&self, a: Act) -> (f32, f32) {
        self.touch.get(&a).map_or((0.0, 1.0), |t| (t.hover, t.press.v))
    }
    pub fn step(&mut self, dt: f32) -> bool {
        for a in [self.hot, self.held].into_iter().flatten() {
            self.touch.entry(a).or_insert(Touch { hover: 0.0, press: Spring::new(1.0, 420.0, 0.42) });
        }
        let (hot, held, calm) = (self.hot, self.held, self.calm);
        let mut busy = false;
        self.touch.retain(|a, t| {
            let to = if Some(*a) == hot && (held.is_none() || held == hot) { 1.0 } else { 0.0 };
            if (t.hover - to).abs() > 0.004 {
                t.hover += (to - t.hover) * (1.0 - (-dt * 18.0).exp());
                busy = true;
            } else {
                t.hover = to;
            }
            t.press.to = if Some(*a) == held && held == hot { 0.86 } else { 1.0 };
            busy |= t.press.step(dt, calm);
            t.hover > 0.0 || !t.press.still() || Some(*a) == held
        });
        busy
    }

    /* ───────── controls ───────── */

    /// A round button with an icon.
    pub fn button(&mut self, r: Rect, i: Icon, size: f32, act: Act, on: bool, a: f32, tip: &'static str) {
        let (h, k) = self.feel(act);
        let (cx, cy) = r.mid();
        let ink = self.th.ink;
        let bg = if on { self.th.f2 } else { self.th.f1 * h };
        let s = r.w.min(r.h) * k;
        self.d.b(cx - s / 2.0, cy - s / 2.0, s, s, ink, bg, s / 2.0);
        self.d.icon_k(i, cx, cy, size, k, ink, a);
        self.zone(r, act, tip);
    }

    /// Words broken into lines that are not wider than `w`.
    pub fn wrap(&mut self, s: &str, w: f32, size: f32, wt: u16) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for part in s.split('\n') {
            let mut line = String::new();
            for word in part.split(' ') {
                let next = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if !line.is_empty() && self.d.text.width(&next, size, wt) > w {
                    out.push(std::mem::replace(&mut line, word.to_string()));
                } else {
                    line = next;
                }
            }
            out.push(line);
        }
        out
    }

    /// A line of text that can be typed into. `x` is where the text starts.
    #[allow(clippy::too_many_arguments)]
    pub fn field(&mut self, f: &mut Field, r: Rect, size: f32, wt: u16, focus: bool, hint: &str, a: f32) {
        let (ink, y) = (self.th.ink, r.y + r.h / 2.0);
        self.d.clip(r, 0.0, 0.0);
        if f.text.is_empty() {
            self.d.text(hint, r.x, y, size, wt, ink, INK2 * a);
        }
        let caret = self.d.text.width(&f.text[..f.b], size, wt);
        if focus {
            let room = r.w - 4.0;
            f.scroll = f.scroll.clamp((caret - room).max(0.0), caret);
            if f.a != f.b {
                let (lo, hi) = (f.a.min(f.b), f.a.max(f.b));
                let (p, q) = (self.d.text.width(&f.text[..lo], size, wt), self.d.text.width(&f.text[..hi], size, wt));
                self.d.b(r.x + p - f.scroll, y - size * 0.72, q - p, size * 1.44, ink, 0.22 * a, 3.0);
            }
        } else {
            f.scroll = 0.0;
        }
        let x = r.x - f.scroll;
        let s = f.text.clone();
        self.d.text(&s, x, y, size, wt, ink, a);
        if focus && f.a == f.b && f.blink < 0.55 {
            self.d.b(x + caret - 0.5, y - size * 0.66, 1.5, size * 1.32, ink, a, 0.75);
        }
        self.d.unclip();
        f.origin = (x, size, wt);
    }
    /// The place in a field's text that is nearest to `x`.
    pub fn caret_at(&mut self, f: &Field, x: f32) -> usize {
        let (left, size, wt) = f.origin;
        let mut best = (f32::MAX, 0);
        for i in f.text.char_indices().map(|c| c.0).chain([f.text.len()]) {
            let d = (left + self.d.text.width(&f.text[..i], size, wt) - x).abs();
            if d < best.0 {
                best = (d, i);
            }
        }
        best.1
    }
}

/* ───────── text fields ───────── */

#[derive(Default, Clone)]
pub struct Field {
    pub text: String,
    /// where a selection began, and where the caret is
    pub a: usize,
    pub b: usize,
    scroll: f32,
    pub blink: f32,
    origin: (f32, f32, u16),
}
impl Field {
    pub fn with(s: &str) -> Field {
        Field { text: s.into(), a: 0, b: s.len(), ..Default::default() }
    }
    pub fn range(&self) -> std::ops::Range<usize> {
        self.a.min(self.b)..self.a.max(self.b)
    }
    pub fn put(&mut self, s: &str) {
        let s: String = s.chars().filter(|c| !c.is_control()).collect();
        let r = self.range();
        self.a = r.start + s.len();
        self.text.replace_range(r, &s);
        self.b = self.a;
        self.blink = 0.0;
    }
    fn hop(&self, back: bool, word: bool) -> usize {
        let s = &self.text;
        let edge = |i: usize| s[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric()) != s[i..].chars().next().is_some_and(|c| c.is_alphanumeric());
        let mut i = self.b;
        loop {
            let next = if back { s[..i].char_indices().next_back().map(|c| c.0) } else { s[i..].chars().next().map(|c| i + c.len_utf8()) };
            let Some(n) = next else { return i };
            i = n;
            let stop = if back { s[i..].chars().next().is_some_and(|c| c.is_alphanumeric()) } else { s[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric()) };
            if !word || (edge(i) && stop) {
                return i;
            }
        }
    }
    pub fn go(&mut self, to: usize, select: bool) {
        self.b = to;
        if !select {
            self.a = to;
        }
        self.blink = 0.0;
    }
    pub fn arrow(&mut self, back: bool, word: bool, select: bool) {
        let r = self.range();
        let to = if !select && !r.is_empty() && !word { if back { r.start } else { r.end } } else { self.hop(back, word) };
        self.go(to, select);
    }
    pub fn erase(&mut self, back: bool, word: bool) {
        if self.a == self.b {
            self.a = self.hop(back, word);
        }
        self.put("");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_and_moving_in_a_field() {
        let mut f = Field::with("Rimba Malam");
        f.go(f.text.len(), false);
        f.arrow(true, true, false);
        assert_eq!(f.b, 6);
        f.arrow(true, true, true);
        assert_eq!((f.a, f.b), (6, 0));
        f.put("Hutan ");
        assert_eq!(f.text, "Hutan Malam");
        f.erase(true, false);
        assert_eq!(f.text, "HutanMalam");
        f.erase(false, true);
        assert_eq!(f.text, "Hutan");
        f.put("♯é\n");
        f.erase(true, false);
        assert_eq!(f.text, "Hutan♯");
    }

    #[test]
    fn springs_settle() {
        let mut s = Spring::new(0.0, 230.0, 0.8);
        s.to = 1.0;
        let mut n = 0;
        while s.step(1.0 / 60.0, false) {
            n += 1;
            assert!(n < 200);
        }
        assert_eq!(s.v, 1.0);
    }
}
