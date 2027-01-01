//! Letters and icons, drawn once each into a shared atlas.
//! On a Mac the letters are the system's own (San Francisco); elsewhere they are Inter, which comes with the app.

use super::gpu::{ATLAS, Upload};
use std::collections::HashMap;
use std::rc::Rc;
use swash::scale::{Render, ScaleContext, Source};
use swash::shape::ShapeContext;
use swash::zeno::{Cap, Format, Join, Mask, Stroke, Transform, Vector};
use swash::{FontRef, GlyphId};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Icon {
    Side, Home, Clock, Gear, Theme, Find, Plus, Close, Left, Right, Up, Down, Check, Star, Starred, Folder, Play, Stop, Save, Again,
    Convert, Compress, Resize, Crop, Rotate, Flip, Split, Film, Download, Recipe, Share, Drop, Tag, Shield, Qr, Video, Bin, Warn, Paste, Photo, Grid,
}
impl Icon {
    /// Every arc carries its own letter: the reader of these takes only the first of a run.
    fn path(self) -> &'static str {
        use Icon::*;
        match self {
            Side => "M4.5 4h11A1.5 1.5 0 0 1 17 5.5v9a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 3 14.5v-9A1.5 1.5 0 0 1 4.5 4zM8 4v12",
            Home => "M3.5 5.500h5v5h-5zM11.500 5.500h5M11.500 8h3.500M3.500 14h13",
            Clock => "M10 3.200a6.800 6.800 0 1 0 0 13.600a6.800 6.800 0 0 0 0-13.600zM10 6.200V10l2.800 1.800",
            Gear => "M5 3.5v6M5 14.5v2M10 3.5v1.5M10 9.5v7M15 3.5v7.5M15 15.5v1M3 12h4M8 7.2h4M13 13.2h4",
            Theme => "M10 3.2a6.8 6.8 0 1 0 0 13.6a6.8 6.8 0 0 0 0-13.6z",
            Find => "M8.8 3.6a5.2 5.2 0 1 0 0 10.4a5.2 5.2 0 0 0 0-10.4zM12.7 12.7l3.7 3.7",
            Plus => "M10 4.5v11M4.5 10h11",
            Close => "M5.5 5.5l9 9M14.5 5.5l-9 9",
            Left => "M12.5 5l-5 5 5 5",
            Right => "M7.5 5l5 5-5 5",
            Up => "M5.5 12.2l4.5-4.6 4.5 4.6",
            Down => "M5.5 7.8l4.5 4.6 4.5-4.6",
            Check => "M4.5 10.6l3.6 3.7 7.4-8.4",
            Star | Starred => "M10 3.200l2.100 4.300 4.700.700-3.400 3.300.800 4.700L10 14l-4.200 2.200.800-4.700L3.200 8.200l4.700-.700z",
            Folder => "M3 6A1.500 1.500 0 0 1 4.500 4.500h3L9.200 6.500h6.300A1.500 1.500 0 0 1 17 8v6a1.500 1.500 0 0 1-1.500 1.500h-11A1.500 1.500 0 0 1 3 14z",
            Play => "M7 4.6v10.8L15.5 10z",
            Stop => "M6 6h8v8H6z",
            Save => "M10 3.500v8.500M6.500 8.800L10 12.300l3.500-3.500M4 16h12",
            Again => "M15.800 8A6.200 6.200 0 1 0 16.200 10.500M16.200 4.200V8h-3.800",
            Convert => "M4 8h11.500M12.500 4.800L15.700 8M16 12H4.500M7.500 15.200L4.300 12",
            Compress => "M4 4l4.500 4.500M8.500 5v3.500H5M16 16l-4.500-4.500M11.500 15v-3.500H15",
            Resize => "M11.500 8.500L16 4M12 4h4v4M8.500 11.500L4 16M4 12v4h4",
            Crop => "M6 2.800V14h11.200M2.800 6H14v11.200",
            Rotate => "M15.500 7.500A6.300 6.300 0 1 0 16.300 11M16 3.800v3.900h-3.900",
            Flip => "M10 3v14M7 6v8H2.800zM13 6v8h4.200z",
            Split => "M4.500 4h11A1.500 1.500 0 0 1 17 5.500v9a1.500 1.500 0 0 1-1.500 1.500h-11A1.500 1.500 0 0 1 3 14.500v-9A1.500 1.500 0 0 1 4.500 4zM7.700 4v12M12.300 4v12",
            Film => "M4.500 4h11A1.500 1.500 0 0 1 17 5.500v9a1.500 1.500 0 0 1-1.500 1.500h-11A1.500 1.500 0 0 1 3 14.500v-9A1.500 1.500 0 0 1 4.500 4zM6.500 4v12M13.500 4v12M3 8h3.500M3 12h3.500M13.500 8H17M13.500 12H17",
            Download => "M10 3.200a6.800 6.800 0 1 0 0 13.600a6.800 6.800 0 0 0 0-13.600zM10 6.500v6.500M7.300 10.500L10 13.200l2.700-2.700",
            Recipe => "M7.500 5.500h9M7.500 10h9M7.500 14.500h9M3.500 5.500l.800.800 1.400-1.600M3.500 10l.800.800 1.400-1.600M3.500 14.500l.800.800 1.400-1.600",
            Share => "M6.500 3h7A1.500 1.500 0 0 1 15 4.500v11a1.500 1.500 0 0 1-1.500 1.500h-7A1.500 1.500 0 0 1 5 15.500v-11A1.500 1.500 0 0 1 6.500 3zM8.800 14.500h2.400M8 6.500h4v4h-4z",
            Drop => "M10 3.200c2.600 3.200 4.600 5.600 4.600 8.200a4.600 4.600 0 0 1-9.200 0c0-2.600 2-5 4.600-8.200zM8 11.800a2 2 0 0 0 2 2",
            Tag => "M3.500 4.500v5L11 17l6-6L9.500 3.500h-5A1 1 0 0 0 3.500 4.500zM7 7h.100",
            Shield => "M10 3l6 2.200v4.300c0 3.600-2.400 6.200-6 7.500c-3.600-1.300-6-3.900-6-7.500V5.200zM7.500 9.800l1.800 1.800 3.200-3.600",
            Qr => "M3.500 3.500h5v5h-5zM11.500 3.500h5v5h-5zM3.500 11.500h5v5h-5zM11.500 11.500h2v2h-2zM16.500 11.500v2M14.500 16.500h2M11.500 16.500h.100",
            Video => "M4.500 5.500h7A1.500 1.500 0 0 1 13 7v6a1.500 1.500 0 0 1-1.500 1.500h-7A1.500 1.500 0 0 1 3 13V7A1.500 1.500 0 0 1 4.500 5.500zM13 9l4-2.500v7L13 11",
            Grid => "M4 4h4.500v4.500H4zM11.500 4H16v4.500h-4.500zM4 11.500h4.500V16H4zM11.500 11.500H16V16h-4.500z",
            Bin => "M4 6h12M8 6V4h4v2M5.500 6l.700 10h7.600l.700-10",
            Warn => "M10 3.500L17 16H3zM10 8.500v3.500M10 14v.100",
            Paste => "M7 4.500H5v12h10v-12h-2M7.500 3h5v3h-5z",
            Photo => "M4.500 4h11A1.500 1.500 0 0 1 17 5.500v9a1.500 1.500 0 0 1-1.500 1.500h-11A1.500 1.500 0 0 1 3 14.500v-9A1.500 1.500 0 0 1 4.500 4zM3.500 14l4-4 3 3 2-2 4 4M12.500 7.500h.100",
        }
    }
    fn solid(self) -> bool {
        matches!(self, Icon::Play | Icon::Stop | Icon::Starred)
    }
    fn width() -> f32 {
        1.7
    }
}

#[derive(Clone, Copy)]
struct Slot {
    uv: [f32; 4],
    /// box in physical pixels, from the pen position on the baseline
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

/// A piece of a word, ready to place: atlas corner, then offset and size in points.
#[derive(Clone, Copy)]
pub struct Quad {
    pub uv: [f32; 4],
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

struct Run {
    glyphs: Vec<(u8, GlyphId, f32)>,
    width: f32,
}

struct Face {
    font: FontRef<'static>,
}

pub struct Text {
    faces: Vec<Face>,
    system: bool,
    spare: Vec<&'static str>,
    shape: ShapeContext,
    scale: ScaleContext,
    runs: HashMap<(u16, u16, bool), HashMap<Box<str>, Rc<Run>>>,
    count: usize,
    glyphs: HashMap<(u8, GlyphId, u16, u16, u8), Option<Slot>>,
    icons: HashMap<(Icon, u16, u8), Slot>,
    pen: (u32, u32, u32),
    pub uploads: Vec<Upload>,
    /// the atlas was wiped, so anything already placed this frame has to be placed again
    pub stale: bool,
    pub dpr: f32,
}

/// Space that San Francisco puts between letters at each size, in points (Apple's published table).
fn tracking(size: f32) -> f32 {
    const T: [f32; 24] = [0.41, 0.37, 0.33, 0.24, 0.17, 0.12, 0.06, 0.0, -0.08, -0.15, -0.23, -0.31, -0.43, -0.44, -0.45, -0.45, -0.36, -0.26, -0.10, 0.07, 0.15, 0.22, 0.29, 0.35];
    let i = (size - 4.0).clamp(0.0, 22.0);
    let k = i as usize;
    T[k] + (T[k + 1] - T[k]) * (i - k as f32)
}

fn face_of(bytes: &'static [u8]) -> Option<FontRef<'static>> {
    FontRef::from_index(bytes, 0)
}

impl Text {
    pub fn new(dpr: f32, bundled: bool) -> Text {
        let mut faces = vec![];
        if cfg!(target_os = "macos") && !bundled {
            if let Ok(b) = std::fs::read("/System/Library/Fonts/SFNS.ttf") {
                if let Some(font) = face_of(b.leak()).filter(|f| f.variations().len() > 0) {
                    faces.push(Face { font });
                }
            }
        }
        let system = !faces.is_empty();
        let inter: [&'static [u8]; 4] = [
            include_bytes!("../../assets/fonts/Inter-Regular.ttf"), include_bytes!("../../assets/fonts/Inter-Medium.ttf"),
            include_bytes!("../../assets/fonts/Inter-SemiBold.ttf"), include_bytes!("../../assets/fonts/Inter-Bold.ttf"),
        ];
        faces.extend(inter.into_iter().map(|b| Face { font: face_of(b).expect("the bundled font is whole") }));
        // for names in other scripts; read only when one turns up
        let spare = if cfg!(target_os = "macos") {
            vec!["/System/Library/Fonts/Supplemental/Arial Unicode.ttf", "/System/Library/Fonts/SFArabic.ttf"]
        } else {
            vec!["C:\\Windows\\Fonts\\seguisym.ttf", "C:\\Windows\\Fonts\\segoeui.ttf", "C:\\Windows\\Fonts\\msyh.ttc", "C:\\Windows\\Fonts\\malgun.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"]
        };
        Text { faces, system, spare, shape: ShapeContext::new(), scale: ScaleContext::new(), runs: HashMap::new(), count: 0, glyphs: HashMap::new(), icons: HashMap::new(), pen: (1, 1, 0), uploads: vec![], stale: false, dpr }
    }

    pub fn set_dpr(&mut self, d: f32) {
        if d != self.dpr {
            self.dpr = d;
            self.wipe();
        }
    }
    /// Forgets every letter that was drawn, so they are drawn and handed over again.
    pub fn wipe(&mut self) {
        self.glyphs.clear();
        self.icons.clear();
        self.pen = (1, 1, 0);
        self.uploads.clear();
        self.stale = true;
    }

    fn inter(&self, weight: u16) -> u8 {
        self.system as u8 + ((weight.clamp(400, 700) - 400) / 100) as u8
    }

    /// The face that has this letter.
    fn face_for(&mut self, c: char, weight: u16) -> u8 {
        let first = if self.system { 0 } else { self.inter(weight) };
        if self.faces[first as usize].font.charmap().map(c) != 0 || c.is_control() {
            return first;
        }
        let base = self.system as usize + 4;
        loop {
            for i in (self.system as usize..self.faces.len()).filter(|&i| i >= base || i == self.inter(weight) as usize) {
                if self.faces[i].font.charmap().map(c) != 0 {
                    return i as u8;
                }
            }
            if self.spare.is_empty() {
                return first;
            }
            let path = self.spare.remove(0);
            if let Some(font) = std::fs::read(path).ok().and_then(|b| face_of(b.leak())) {
                self.faces.push(Face { font });
            }
        }
    }

    fn run(&mut self, s: &str, size: f32, weight: u16, even: bool) -> Rc<Run> {
        let key = ((size * 8.0) as u16, weight, even);
        if let Some(r) = self.runs.get(&key).and_then(|m| m.get(s)) {
            return r.clone();
        }
        let mut run = Run { glyphs: vec![], width: 0.0 };
        let mut parts: Vec<(u8, String)> = vec![];
        for c in s.chars() {
            let f = if c == ' ' { parts.last().map_or_else(|| self.face_for(c, weight), |p| p.0) } else { self.face_for(c, weight) };
            match parts.last_mut() {
                Some(p) if p.0 == f => p.1.push(c),
                _ => parts.push((f, c.to_string())),
            }
        }
        for (f, part) in parts {
            let own = self.system && f == 0;
            let gap = if own { tracking(size) } else if f < self.system as u8 + 4 { -0.006 * size } else { 0.0 };
            let vars: &[(&str, f32)] = if own { &[("wght", weight as f32), ("opsz", size.clamp(17.0, 28.0))] } else { &[] };
            let feats: &[(&str, u16)] = if even { &[("tnum", 1)] } else { &[] };
            let mut sh = self.shape.builder(self.faces[f as usize].font).size(size).variations(vars.iter()).features(feats.iter()).build();
            sh.add_str(&part);
            let (glyphs, width) = (&mut run.glyphs, &mut run.width);
            sh.shape_with(|c| {
                for g in c.glyphs {
                    glyphs.push((f, g.id, *width + g.x));
                    *width += g.advance;
                }
                *width += gap;
            });
        }
        let run = Rc::new(run);
        self.count += 1;
        if self.count > 6000 {
            self.runs.clear();
            self.count = 0;
        }
        self.runs.entry(key).or_default().insert(s.into(), run.clone());
        run
    }

    pub fn width(&mut self, s: &str, size: f32, weight: u16) -> f32 {
        self.run(s, size, weight, false).width
    }

    /// Finds room in the atlas for w × h pixels.
    fn room(&mut self, w: u32, h: u32) -> (u32, u32) {
        let (mut x, mut y, mut row) = self.pen;
        if x + w + 1 > ATLAS {
            (x, y, row) = (1, y + row + 1, 0);
        }
        if y + h + 1 > ATLAS {
            self.wipe();
            (x, y, row) = (1, 1, 0);
        }
        self.pen = (x + w + 1, y, row.max(h));
        (x, y)
    }

    fn put(&mut self, w: u32, h: u32, px: Vec<u8>, x: f32, y: f32) -> Slot {
        let (ax, ay) = self.room(w, h);
        self.uploads.push(Upload { x: ax, y: ay, w, h, px });
        let a = ATLAS as f32;
        Slot { uv: [ax as f32 / a, ay as f32 / a, w as f32 / a, h as f32 / a], x, y, w: w as f32, h: h as f32 }
    }

    /// Places a word with its left edge at `x` and its capitals centred on `y`. Returns its width.
    #[allow(clippy::too_many_arguments)]
    pub fn place(&mut self, s: &str, x: f32, y: f32, size: f32, weight: u16, even: bool, align: f32, out: &mut impl FnMut(Quad)) -> f32 {
        let run = self.run(s, size, weight, even);
        let d = self.dpr;
        let left = (x - run.width * align) * d;
        let cap = if self.system { 0.705 } else { 0.727 };
        let base = ((y + size * cap * 0.5) * d).round();
        let px = (size * d * 8.0) as u16;
        for &(f, id, gx) in &run.glyphs {
            let p = left + gx * d;
            let whole = p.floor();
            let sub = ((p - whole) * 4.0) as u8;
            let key = (f, id, px, weight, sub);
            let slot = match self.glyphs.get(&key) {
                Some(s) => *s,
                None => {
                    let own = self.system && f == 0;
                    let vars: &[(&str, f32)] = if own { &[("wght", weight as f32), ("opsz", size.clamp(17.0, 28.0))] } else { &[] };
                    let mut sc = self.scale.builder(self.faces[f as usize].font).size(size * d).hint(false).variations(vars.iter()).build();
                    let img = Render::new(&[Source::Outline]).format(Format::Alpha).offset(Vector::new(sub as f32 / 4.0 + 0.125, 0.0)).render(&mut sc, id);
                    let slot = img.filter(|i| i.placement.width > 0 && i.placement.height > 0).map(|i| {
                        let p = i.placement;
                        self.put(p.width, p.height, i.data, p.left as f32, -p.top as f32)
                    });
                    self.glyphs.insert(key, slot);
                    slot
                }
            };
            if let Some(s) = slot {
                out(Quad { uv: s.uv, x: (whole + s.x) / d, y: (base + s.y) / d, w: s.w / d, h: s.h / d });
            }
        }
        run.width
    }

    /// Places an icon centred on a point. `size` is the side of its 20-unit box.
    pub fn icon(&mut self, i: Icon, x: f32, y: f32, size: f32, half: bool, out: &mut impl FnMut(Quad)) {
        let d = self.dpr;
        let key = (i, (size * d * 8.0) as u16, half as u8);
        let slot = match self.icons.get(&key) {
            Some(s) => *s,
            None => {
                let k = size * d / 20.0;
                let path = if half { "M10 3.2a6.8 6.8 0 0 1 0 13.6z" } else { i.path() };
                let mut st = Stroke::new(Icon::width());
                st.cap(Cap::Round).join(Join::Round);
                let t = Some(Transform::scale(k, k));
                let render = |solid: bool| {
                    let mut m = Mask::new(path);
                    if !solid {
                        m.style(st);
                    }
                    m.transform(t).format(Format::Alpha).render()
                };
                // solid icons keep their round-cornered outline, as they did in the preview
                let (mut px, mut p) = render(half);
                if i.solid() && !half {
                    let (q, r) = render(true);
                    for y in 0..r.height as i32 {
                        for x in 0..r.width as i32 {
                            let (a, b) = (x + r.left - p.left, y + r.top - p.top);
                            if a >= 0 && b >= 0 && a < p.width as i32 && b < p.height as i32 {
                                let v = &mut px[(b * p.width as i32 + a) as usize];
                                *v = (*v).max(q[(y * r.width as i32 + x) as usize]);
                            }
                        }
                    }
                }
                if p.width == 0 || p.height == 0 {
                    (px, p.width, p.height) = (vec![0], 1, 1);
                }
                let s = self.put(p.width, p.height, px, p.left as f32, p.top as f32);
                self.icons.insert(key, s);
                s
            }
        };
        let (l, t) = (((x - size / 2.0) * d).round(), ((y - size / 2.0) * d).round());
        out(Quad { uv: slot.uv, x: (l + slot.x) / d, y: (t + slot.y) / d, w: slot.w / d, h: slot.h / d });
    }
}
