//! Drawing: boxes, letters, icons and glass, collected in order and handed to the graphics chip once a frame.

pub mod gpu;
pub mod text;

pub use text::Icon;

use gpu::{Inst, MELT, Op, Pane, Photo, Stage};
use text::{Quad, Text};

pub type Rgb = [f32; 3];
pub const BLACK: Rgb = [0.0; 3];
pub const WHITE: Rgb = [1.0; 3];

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let v = ((v - a) / (b - a)).clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}
pub fn blend(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)]
}
pub const fn hex(h: u32) -> Rgb {
    [(h >> 16 & 255) as f32 / 255.0, (h >> 8 & 255) as f32 / 255.0, (h & 255) as f32 / 255.0]
}

/// The colours that can be chosen in Settings: deep on a light background, bright on a dark one.
pub const ACCENTS: [(&str, Rgb, Rgb); 6] = [
    ("Ocean", hex(0x0057b8), hex(0x80beff)), ("Iris", hex(0x6a00a8), hex(0xd3a1ff)), ("Rose", hex(0xb00020), hex(0xff93aa)),
    ("Mint", hex(0x006b3c), hex(0x6fe0b1)), ("Amber", hex(0x9a4d00), hex(0xffc477)), ("Lagoon", hex(0x007c91), hex(0x6dddeb)),
];
/// Two colours for the tile behind a tool's icon.
pub const TILES: [(Rgb, Rgb); 6] = [
    (hex(0xff835d), hex(0xd83051)), (hex(0x45b8ff), hex(0x215ed7)), (hex(0xba7eff), hex(0x7439d6)),
    (hex(0x25cbb5), hex(0x007c78)), (hex(0xffbc58), hex(0xc65b06)), (hex(0xee76a5), hex(0xa23fd1)),
];

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}
impl Rect {
    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn mid(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    pub fn grow(&self, d: f32) -> Rect {
        rect(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d)
    }
}

/// Every colour and strength of the interface, somewhere between light and dark.
#[derive(Clone, Copy)]
pub struct Theme {
    pub bg: Rgb,
    pub ink: Rgb,
    /// the colour the person chose, and what is written on it
    pub accent: Rgb,
    pub on: Rgb,
    pub good: Rgb,
    pub busy: Rgb,
    pub f1: f32,
    pub f2: f32,
    pub hi: f32,
    pub ed: f32,
    pub shade: f32,
    pub sat: f32,
    pub panel: [f32; 4],
    pub plate: [f32; 4],
    /// the glass that pages are made of
    pub card: [f32; 4],
    pub dark: f32,
}
/// Secondary text.
pub const INK2: f32 = 0.66;
/// Text that only accompanies.
pub const INK3: f32 = 0.58;
pub const REC: Rgb = [1.0, 0.271, 0.227];

impl Theme {
    /// `t` runs from 0 (light) to 1 (dark). `solid` makes the panels nearly opaque.
    pub fn at(t: f32, solid: bool, accent: u8) -> Theme {
        let c = |a: u32, b: u32| {
            let f = |h: u32, s: u32| (h >> s & 255) as f32 / 255.0;
            [16, 8, 0].map(|s| mix(f(a, s), f(b, s), t))
        };
        let n = |a, b| mix(a, b, t);
        let q = |a: [f32; 4], b: [f32; 4]| std::array::from_fn(|i| mix(a[i], b[i], t));
        let (_, deep, bright) = ACCENTS[accent as usize % ACCENTS.len()];
        let mut th = Theme {
            bg: c(0xf1f3f8, 0x15171c), ink: c(0x111113, 0xffffff),
            accent: blend(deep, bright, t), on: c(0xffffff, 0x10141b), good: c(0x1f8a3f, 0x4fd873), busy: c(0xb35c00, 0xffa63d),
            f1: n(0.078, 0.11), f2: n(0.149, 0.2),
            hi: n(0.75, 0.46), ed: n(0.34, 0.05), shade: n(0.4, 1.0), sat: n(1.25, 1.35),
            panel: q([1.0, 1.0, 1.0, 0.56], [0.15, 0.15, 0.165, 0.56]),
            plate: q([1.0, 1.0, 1.0, 0.46], [0.21, 0.21, 0.225, 0.46]),
            card: q([1.0, 1.0, 1.0, 0.62], [0.3, 0.32, 0.37, 0.26]),
            dark: t,
        };
        if solid {
            (th.panel[3], th.plate[3], th.card[3]) = (0.94, 0.94, 0.9);
        }
        th
    }
    /// Something went wrong; readable on both backgrounds.
    pub fn bad(&self) -> Rgb {
        blend(hex(0xb3261e), hex(0xff8a80), self.dark)
    }
}

/// How a kind of glass is made: rim width, depth, colour split, shadow (strength, drop, spread).
#[derive(Clone, Copy)]
pub struct Kind {
    bz: f32,
    dp: f32,
    ca: f32,
    sh: [f32; 3],
}
pub const PANEL: Kind = Kind { bz: 22.0, dp: 36.0, ca: 0.045, sh: [0.34, 16.0, 52.0] };
pub const PILL: Kind = Kind { bz: 16.0, dp: 26.0, ca: 0.055, sh: [0.24, 8.0, 28.0] };
pub const CAP: Kind = Kind { bz: 12.0, dp: 20.0, ca: 0.07, sh: [0.3, 4.0, 15.0] };
pub const CARD: Kind = Kind { bz: 14.0, dp: 22.0, ca: 0.05, sh: [0.16, 6.0, 26.0] };

/// One shape of glass. Shapes given together flow into each other.
#[derive(Clone, Copy)]
pub struct Melt {
    pub r: Rect,
    pub round: f32,
    pub frost: f32,
    pub tint: [f32; 4],
}

#[derive(Clone, Copy)]
pub struct Look {
    pub a: f32,
    pub reach: f32,
    pub mag: f32,
    pub hi: f32,
    pub sh: f32,
}
impl Default for Look {
    fn default() -> Look {
        Look { a: 1.0, reach: 10.0, mag: 0.0, hi: 1.0, sh: 1.0 }
    }
}

const OPEN: [f32; 4] = [-1e6, -1e6, 1e6, 1e6];

pub struct Draw {
    pub text: Text,
    pub w: f32,
    pub h: f32,
    pub inst: Vec<Inst>,
    pub stages: Vec<Stage>,
    /// photos that the graphics chip does not have yet, and ones it may forget
    pub photos: Vec<Photo>,
    pub gone: Vec<u32>,
    first: u32,
    run: (f32, f32),
    clip: [f32; 4],
    edge: [f32; 2],
    saved: Vec<([f32; 4], [f32; 2])>,
    /// multiplies the opacity of everything drawn
    pub fade: f32,
    /// pointer place and how strongly glass glows around it
    pub light: [f32; 3],
    /// 0..1 while the window opens: glass grows out of nothing
    pub boot: f32,
}

impl Draw {
    pub fn new(dpr: f32, bundled: bool) -> Draw {
        Draw { text: Text::new(dpr, bundled), w: 0.0, h: 0.0, inst: vec![], stages: vec![], photos: vec![], gone: vec![], first: 0, run: (1.0, 1.0), clip: OPEN, edge: [0.0; 2], saved: vec![], fade: 1.0, light: [0.0; 3], boot: 1.0 }
    }

    pub fn begin(&mut self, w: f32, h: f32) {
        (self.w, self.h) = (w, h);
        self.inst.clear();
        self.stages.clear();
        self.stages.push(Stage::default());
        self.first = 0;
        self.run = (1.0, 1.0);
        self.clip = OPEN;
        self.edge = [0.0; 2];
        self.saved.clear();
        self.fade = 1.0;
    }
    fn close(&mut self) {
        let end = self.inst.len() as u32;
        if end > self.first {
            let (alpha, zoom) = self.run;
            self.stages.last_mut().unwrap().ops.push(Op::Shapes { range: self.first..end, alpha, zoom });
        }
        self.first = end;
    }
    /// What follows is drawn with this opacity, and scaled about the middle of the window.
    #[allow(dead_code)] // not needed by any page yet
    pub fn group(&mut self, alpha: f32, zoom: f32) {
        self.close();
        self.run = (alpha, zoom);
    }
    /// Starts the next layer: its glass bends everything drawn until now.
    pub fn stage(&mut self) {
        self.close();
        self.run = (1.0, 1.0);
        self.stages.push(Stage::default());
    }
    pub fn end(&mut self) {
        self.close();
    }

    pub fn glass(&mut self, shapes: &[Melt], k: Kind, th: &Theme, o: Look) {
        let a = o.a * self.fade * self.boot.max(0.0);
        if a < 0.004 || shapes.is_empty() {
            return;
        }
        self.close();
        let (mut x0, mut y0, mut x1, mut y1) = (1e9f32, 1e9f32, -1e9f32, -1e9f32);
        let mut p: Pane = bytemuck::Zeroable::zeroed();
        let n = shapes.len().min(MELT);
        for (i, s) in shapes.iter().take(n).enumerate() {
            (x0, y0, x1, y1) = (x0.min(s.r.x), y0.min(s.r.y), x1.max(s.r.right()), y1.max(s.r.bottom()));
            p.r[i] = [s.r.x, s.r.y, s.r.w.max(1.0), s.r.h.max(1.0)];
            p.t[i] = s.tint;
            p.x[i] = [s.round, s.frost, 0.0, 0.0];
        }
        let m = k.sh[1] + k.sh[2];
        p.quad = [x0 - m, y0 - m, x1 - x0 + 2.0 * m, y1 - y0 + 2.0 * m];
        (p.res, p.n, p.dpr) = ([self.w, self.h], n as f32, self.text.dpr);
        (p.a, p.k, p.bz, p.dp) = (a.min(1.0), o.reach, k.bz, k.dp * self.boot);
        (p.ca, p.mg, p.hi, p.ed) = (k.ca, o.mag, th.hi * o.hi, th.ed);
        p.sat = th.sat;
        p.sh = [k.sh[0] * th.shade * o.sh, k.sh[1], k.sh[2], 0.0];
        p.pt = [self.light[0], self.light[1], self.light[2], 0.0];
        self.stages.last_mut().unwrap().ops.push(Op::Glass(Box::new(p)));
    }

    /// Keeps what follows inside a box; it may fade away towards the bottom and the top.
    pub fn clip(&mut self, r: Rect, bottom: f32, top: f32) {
        self.saved.push((self.clip, self.edge));
        let c = self.clip;
        self.clip = [c[0].max(r.x), c[1].max(r.y), c[2].min(r.right()), c[3].min(r.bottom())];
        self.edge = [bottom, top];
    }
    pub fn unclip(&mut self) {
        (self.clip, self.edge) = self.saved.pop().unwrap_or((OPEN, [0.0; 2]));
    }

    #[allow(clippy::too_many_arguments)]
    fn push(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb, a: f32, p: [f32; 4], u: [f32; 4]) {
        let k = self.clip;
        let a = a * self.fade;
        if a < 0.002 || x > self.w + 40.0 || y > self.h + 40.0 || x + w < -40.0 || y + h < -40.0 || x > k[2] + p[2] || y > k[3] + p[2] || x + w < k[0] - p[2] || y + h < k[1] - p[2] {
            return;
        }
        self.inst.push(Inst { r: [x, y, w, h], c: [c[0], c[1], c[2], a], p, u, k, e: self.edge });
    }
    /// A filled box with round corners.
    #[allow(clippy::too_many_arguments)]
    pub fn b(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb, a: f32, r: f32) {
        self.push(x, y, w, h, c, a, [r, 0.0, 0.0, 0.0], [0.0; 4]);
    }
    pub fn fill(&mut self, r: Rect, c: Rgb, a: f32, round: f32) {
        self.b(r.x, r.y, r.w, r.h, c, a, round);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn ring(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb, a: f32, r: f32, stroke: f32) {
        self.push(x, y, w, h, c, a, [r, stroke, 0.0, 0.0], [0.0; 4]);
    }
    /// A box that runs from one colour at its upper left to another at its lower right.
    pub fn grad(&mut self, r: Rect, from: Rgb, to: Rgb, a: f32, round: f32) {
        self.push(r.x, r.y, r.w, r.h, from, a, [round, 0.0, 0.0, 6.0], [to[0], to[1], to[2], 0.0]);
    }
    /// The same from left to right, without round corners, so that several can stand side by side.
    pub fn across(&mut self, r: Rect, from: Rgb, to: Rgb) {
        self.push(r.x, r.y, r.w, r.h, from, 1.0, [0.0, 0.0, 0.0, 6.0], [to[0], to[1], to[2], 1.0]);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, w: f32, c: Rgb, a: f32) {
        let h = w / 2.0;
        self.push(x0.min(x1) - h, y0.min(y1) - h, (x0 - x1).abs() + w, (y0 - y1).abs() + w, c, a, [h, 0.0, 0.0, 4.0], [x0, y0, x1, y1]);
    }
    /// A broken line around a place where files can be dropped.
    pub fn dashes(&mut self, r: Rect, c: Rgb, a: f32, round: f32, w: f32) {
        let side = |n: f32| {
            let count = (n / 9.0).round().max(1.0);
            (count as usize, n / count)
        };
        let (n, each) = side(r.w - 2.0 * round);
        for i in 0..n {
            let x = r.x + round + (i as f32 + 0.22) * each;
            self.b(x, r.y, each * 0.56, w, c, a, 0.0);
            self.b(x, r.bottom() - w, each * 0.56, w, c, a, 0.0);
        }
        let (n, each) = side(r.h - 2.0 * round);
        for i in 0..n {
            let y = r.y + round + (i as f32 + 0.22) * each;
            self.b(r.x, y, w, each * 0.56, c, a, 0.0);
            self.b(r.right() - w, y, w, each * 0.56, c, a, 0.0);
        }
        let quarter = std::f32::consts::FRAC_PI_2;
        for (k, (x, y)) in [(r.right() - round, r.y + round), (r.right() - round, r.bottom() - round), (r.x + round, r.bottom() - round), (r.x + round, r.y + round)].into_iter().enumerate() {
            for i in 0..3 {
                let t = (k as f32 + (i as f32 + 0.25) / 3.0) * quarter;
                self.arc(x, y, round, w, c, a, t, t + quarter / 6.0);
            }
        }
    }
    /// A box that melts away at its edges: a glow or a shadow.
    #[allow(clippy::too_many_arguments)]
    pub fn soft(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb, a: f32, r: f32, soft: f32) {
        self.push(x, y, w, h, c, a, [r, 0.0, soft, 0.0], [0.0; 4]);
    }
    /// A box whose opacity runs from `a0` to `a1`, left to right or top to bottom.
    #[allow(clippy::too_many_arguments)]
    pub fn fade(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb, a0: f32, a1: f32, down: bool) {
        self.push(x, y, w, h, c, 1.0, [0.0, 0.0, 0.0, 2.0], [a0, a1, down as u8 as f32, 0.0]);
    }
    /// Part of a circle, clockwise from the top.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&mut self, x: f32, y: f32, r: f32, w: f32, c: Rgb, a: f32, from: f32, to: f32) {
        self.push(x - r, y - r, r * 2.0, r * 2.0, c, a, [0.0, w, 0.0, 3.0], [from, to, 0.0, 0.0]);
    }
    /// A photo that fills a box; `uv` is the part of it that shows: left, top, width and height.
    pub fn photo(&mut self, id: u32, r: Rect, uv: [f32; 4], round: f32, a: f32) {
        self.close();
        let n = self.inst.len();
        self.push(r.x, r.y, r.w, r.h, WHITE, a, [round, 0.0, 0.0, 5.0], uv);
        if self.inst.len() > n {
            let (alpha, zoom) = self.run;
            self.stages.last_mut().unwrap().ops.push(Op::Photo { at: n as u32, id, alpha, zoom });
        }
        self.first = self.inst.len() as u32;
    }
    /// A dot that marks a colour, or a ring when it is switched off.
    pub fn dot(&mut self, x: f32, y: f32, size: f32, c: Rgb, a: f32) {
        self.b(x - size / 2.0, y - size / 2.0, size, size, c, a, size / 2.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn words(&mut self, s: &str, x: f32, y: f32, size: f32, wt: u16, c: Rgb, a: f32, align: f32, even: bool) -> f32 {
        if a * self.fade < 0.002 || y < -40.0 || y > self.h + 40.0 {
            return self.text.width(s, size, wt);
        }
        let (k, e, a) = (self.clip, self.edge, a * self.fade);
        let inst = &mut self.inst;
        self.text.place(s, x, y, size, wt, even, align, &mut |q: Quad| {
            if q.x < k[2] && q.y < k[3] && q.x + q.w > k[0] && q.y + q.h > k[1] {
                inst.push(Inst { r: [q.x, q.y, q.w, q.h], c: [c[0], c[1], c[2], a], p: [0.0, 0.0, 0.0, 1.0], u: q.uv, k, e });
            }
        })
    }
    /// Text with its left edge at `x` and its capitals centred on `y`. Returns the width.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, s: &str, x: f32, y: f32, size: f32, wt: u16, c: Rgb, a: f32) -> f32 {
        self.words(s, x, y, size, wt, c, a, 0.0, false)
    }
    /// `align`: 0 left, .5 centre, 1 right.
    #[allow(clippy::too_many_arguments)]
    pub fn text_at(&mut self, s: &str, x: f32, y: f32, size: f32, wt: u16, c: Rgb, a: f32, align: f32) -> f32 {
        self.words(s, x, y, size, wt, c, a, align, false)
    }
    /// Figures that keep their place while they change.
    #[allow(clippy::too_many_arguments)]
    pub fn num(&mut self, s: &str, x: f32, y: f32, size: f32, wt: u16, c: Rgb, a: f32, align: f32) -> f32 {
        self.words(s, x, y, size, wt, c, a, align, true)
    }
    /// Text that ends in … when it is wider than `max`.
    #[allow(clippy::too_many_arguments)]
    pub fn fit(&mut self, s: &str, x: f32, y: f32, max: f32, size: f32, wt: u16, c: Rgb, a: f32) -> f32 {
        let s = self.short(s, max, size, wt);
        self.words(&s, x, y, size, wt, c, a, 0.0, false)
    }
    pub fn short<'a>(&mut self, s: &'a str, max: f32, size: f32, wt: u16) -> std::borrow::Cow<'a, str> {
        if self.text.width(s, size, wt) <= max {
            return s.into();
        }
        let ends: Vec<usize> = s.char_indices().map(|(i, _)| i).collect();
        let (mut lo, mut hi) = (0, ends.len().saturating_sub(1));
        while lo < hi {
            let m = (lo + hi).div_ceil(2);
            if self.text.width(&format!("{}…", s[..ends[m]].trim_end()), size, wt) <= max { lo = m } else { hi = m - 1 }
        }
        if ends.is_empty() || max < size { "".into() } else { format!("{}…", s[..ends[lo]].trim_end()).into() }
    }

    pub fn icon(&mut self, i: Icon, x: f32, y: f32, size: f32, c: Rgb, a: f32) {
        self.icon_k(i, x, y, size, 1.0, c, a);
    }
    /// An icon drawn `k` times its size without being made again: for buttons that give way when pressed.
    #[allow(clippy::too_many_arguments)]
    pub fn icon_k(&mut self, i: Icon, x: f32, y: f32, size: f32, k: f32, c: Rgb, a: f32) {
        let mut q = None;
        self.text.icon(i, x, y, size, &mut |v| q = Some(v));
        if let Some(q) = q {
            self.push(x + (q.x - x) * k, y + (q.y - y) * k, q.w * k, q.h * k, c, a, [0.0, 0.0, 0.0, 1.0], q.uv);
        }
    }
}
