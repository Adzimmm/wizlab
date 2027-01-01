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
    House, Photos, DownCircle, History, Sliders,
    Grid9, FilmStack, Cycle, PhotoDown, PhotoPlus, Resize, CropTurn, Turn,
    At, Phone, Drop, Tag, Shield, Qr, Video,
    Find, Plus, Close, Left, Right, Up, UpDown, Arrow, OpenOut, Check, Star, Starred, Folder, Play, Stop, Save, Inbox, Again, Shrink,
    Link, Paste, PlayBox, Wave, Note, People, Pin, Lock, Alert, Info, Scissors, Sparkles, Split, Sun, Moon, Desktop, Photo, Film, Bin, Palette,
}
impl Icon {
    /// The same shapes as the icons of WizLab for Mac, drawn anew as lines, so that they look alike on every system.
    /// Every arc carries its own letter: the reader of these takes only the first of a run.
    fn path(self) -> &'static str {
        use Icon::*;
        match self {
            Palette => "M10 3a7 7 0 1 0 0 14c1 0 1.500-.700 1.500-1.500c0-1.300-.900-1.400-.900-2.300c0-.800.600-1.200 1.500-1.200h1.900a3 3 0 0 0 3-3c0-3.400-3.100-6-7-6zM6.200 11h.100M7.300 7.300h.100M11.400 6.300h.100",
            House => "M2.900 9.700L10 3.600l7.100 6.100M4.900 8.200V16.200h3.500v-4.700h3.200v4.700h3.500V8.200",
            Photos => "M4.600 7h10.800A1.800 1.800 0 0 1 17.200 8.800v6.200a1.800 1.800 0 0 1-1.800 1.800h-10.800A1.800 1.800 0 0 1 2.800 15v-6.200A1.800 1.800 0 0 1 4.600 7zM3.100 15l3.700-3.500 2.800 2.600 2.300-2.100 4.900 4M12.900 9.800h.100M4.800 4.700h10.400M6.600 2.500h6.800",
            DownCircle => "M10 2.900a7.100 7.100 0 1 0 0 14.200a7.100 7.100 0 0 0 0-14.200zM10 6.300v7.200M7.100 10.700L10 13.600l2.900-2.900",
            History => "M3.400 10a6.600 6.600 0 1 1 1.600 4.300M1.400 8.300L3.400 10.500l2.300-2M10 6.300v3.900l2.700 1.600",
            Sliders => "M3 5.200h6.800M14 5.200h3M3 10h1M8.200 10H17M3 14.800h5.300M12.500 14.800H17M11.900 3.300a1.900 1.900 0 1 0 0 3.800a1.900 1.900 0 0 0 0-3.800zM6.100 8.100a1.900 1.900 0 1 0 0 3.800a1.900 1.900 0 0 0 0-3.800zM10.400 12.900a1.900 1.900 0 1 0 0 3.800a1.900 1.900 0 0 0 0-3.800z",
            Grid9 => "M3 3h3.200v3.200h-3.200zM8.400 3h3.200v3.200h-3.200zM13.800 3h3.200v3.200h-3.200zM3 8.400h3.200v3.200h-3.200zM8.400 8.400h3.200v3.200h-3.200zM13.800 8.400h3.200v3.200h-3.200zM3 13.800h3.200v3.200h-3.200zM8.400 13.800h3.200v3.200h-3.200zM13.800 13.800h3.200v3.200h-3.200z",
            FilmStack => "M4.300 7h11.400A1.500 1.500 0 0 1 17.200 8.500v6.800a1.500 1.500 0 0 1-1.500 1.500h-11.400A1.500 1.500 0 0 1 2.800 15.300v-6.800A1.500 1.500 0 0 1 4.300 7zM6.300 7v9.800M13.700 7v9.800M6.300 11.900h7.400M2.800 10.300h3.500M2.800 13.500h3.500M13.700 10.300h3.500M13.700 13.500h3.500M4.800 4.700h10.400M6.600 2.500h6.800",
            Cycle => "M3.800 8.400A6.400 6.400 0 0 1 15.300 6.400M16.300 2.900v4h-4M16.200 11.600A6.400 6.400 0 0 1 4.700 13.600M3.700 17.100v-4h4",
            PhotoDown => "M10.900 15.600H4.400A1.700 1.700 0 0 1 2.700 13.900V5.700A1.700 1.700 0 0 1 4.400 4h11.200A1.700 1.700 0 0 1 17.300 5.700V9.800M3.200 13l3.300-3.300 2.900 2.700 1.700-1.600M12.700 7.300h.100M15 11.900v5.300M12.800 15.100L15 17.300l2.200-2.200",
            PhotoPlus => "M10.900 15.600H4.400A1.700 1.700 0 0 1 2.700 13.900V5.700A1.700 1.700 0 0 1 4.400 4h11.200A1.700 1.700 0 0 1 17.300 5.700V9.800M3.200 13l3.300-3.300 2.900 2.700 1.700-1.600M12.700 7.300h.100M15 12v5.200M12.400 14.600h5.200",
            Resize => "M8.400 8.400L3.800 3.800M8 3.800H3.800V8M11.600 11.600l4.600 4.600M12 16.200h4.200V12",
            CropTurn => "M6.400 4.300v9.300h9.300M4.300 6.400h9.300v9.300M11.600 2.200a7.900 7.900 0 0 1 6.100 5.700M8.400 17.800a7.900 7.900 0 0 1-6.100-5.700",
            Turn => "M4.300 8.700h6.500a1 1 0 0 1 1 1v6.200a1 1 0 0 1-1 1h-6.500a1 1 0 0 1-1-1v-6.200a1 1 0 0 1 1-1zM8.600 4.500h2.900a4.400 4.400 0 0 1 4.400 4.400v2.300M13.600 9.100l2.300 2.300 2.300-2.300",
            At => "M10 6.900a3.100 3.100 0 1 0 0 6.200a3.100 3.100 0 0 0 0-6.200zM13.100 6.900v4.200a1.900 1.900 0 0 0 3.800 0V10a6.900 6.900 0 1 0-2.700 5.500",
            Phone => "M6.700 2.600h6.600A1.700 1.700 0 0 1 15 4.300v11.400a1.700 1.700 0 0 1-1.700 1.700h-6.600A1.700 1.700 0 0 1 5 15.700v-11.400A1.700 1.700 0 0 1 6.700 2.600zM8.700 15h2.600M7.800 6h4.400v5h-4.400z",
            Drop => "M10 3.200c2.600 3.200 4.600 5.600 4.600 8.200a4.600 4.600 0 0 1-9.200 0c0-2.600 2-5 4.600-8.200zM8 11.800a2 2 0 0 0 2 2",
            Tag => "M3.500 4.500v5L11 17l6-6L9.500 3.500h-5A1 1 0 0 0 3.500 4.500zM7 7h.100",
            Shield => "M10 2.900l6.200 2.300v4.400c0 3.700-2.500 6.300-6.200 7.600c-3.700-1.300-6.200-3.900-6.200-7.600V5.200zM7.400 9.900l1.900 1.900 3.300-3.800",
            Qr => "M3.500 3.500h5v5h-5zM11.500 3.500h5v5h-5zM3.500 11.500h5v5h-5zM11.500 11.500h2v2h-2zM16.500 11.500v2M14.500 16.500h2M11.500 16.500h.100",
            Video => "M4.500 5.500h7A1.500 1.500 0 0 1 13 7v6a1.500 1.500 0 0 1-1.500 1.500h-7A1.500 1.500 0 0 1 3 13V7A1.500 1.500 0 0 1 4.500 5.500zM13 9l4-2.500v7L13 11",
            Find => "M8.800 3.600a5.200 5.200 0 1 0 0 10.400a5.200 5.200 0 0 0 0-10.400zM12.700 12.700l3.700 3.700",
            Plus => "M10 4.500v11M4.500 10h11",
            Close => "M5.500 5.500l9 9M14.500 5.500l-9 9",
            Left => "M12.500 5l-5 5 5 5",
            Right => "M7.500 5l5 5-5 5",
            Up => "M5.500 12.200l4.500-4.600 4.500 4.600",
            UpDown => "M6.800 7.900L10 4.700l3.200 3.200M6.800 12.100L10 15.300l3.200-3.200",
            Arrow => "M3.800 10h12.400M11.400 5.200L16.200 10l-4.800 4.800",
            OpenOut => "M6 14L14 6M7.300 6H14v6.700",
            Check => "M4.500 10.600l3.600 3.700 7.400-8.400",
            Star | Starred => "M10 3.200l2.100 4.300 4.700.700-3.400 3.300.800 4.700L10 14l-4.200 2.200.800-4.700L3.200 8.200l4.700-.700z",
            Folder => "M3 6A1.500 1.500 0 0 1 4.500 4.500h3L9.200 6.500h6.300A1.500 1.500 0 0 1 17 8v6a1.500 1.500 0 0 1-1.500 1.500h-11A1.500 1.500 0 0 1 3 14zM3 9h14",
            Play => "M7 4.600v10.800L15.500 10z",
            Stop => "M6 6h8v8H6z",
            Save => "M10 3.300v8.900M6.400 8.800L10 12.400l3.600-3.600M4 16.200h12",
            Inbox => "M6.900 7.300H5.700A1.500 1.500 0 0 0 4.200 8.800v6.700a1.500 1.500 0 0 0 1.500 1.500h8.600a1.500 1.500 0 0 0 1.500-1.500v-6.700a1.500 1.500 0 0 0-1.500-1.500h-1.200M10 2.700v9.300M7.100 9.200L10 12.100l2.900-2.900",
            Again => "M15.800 8A6.200 6.200 0 1 0 16.200 10.500M16.200 4.200V8h-3.800",
            Shrink => "M3.800 3.800l4.700 4.700M8.500 4.500v4h-4M16.200 16.200l-4.700-4.700M11.500 15.500v-4h4",
            Link => "M8.600 11.400a3.100 3.100 0 0 1 0-4.400l2.400-2.400a3.100 3.100 0 0 1 4.400 4.400l-1.300 1.300M11.400 8.600a3.100 3.100 0 0 1 0 4.400l-2.400 2.400a3.100 3.100 0 0 1-4.400-4.400l1.300-1.300",
            Paste => "M7 4.500H5v12h10v-12h-2M7.500 3h5v3h-5z",
            PlayBox => "M4.400 4.300h11.200A1.700 1.700 0 0 1 17.300 6v8a1.700 1.700 0 0 1-1.700 1.700h-11.200A1.700 1.700 0 0 1 2.700 14v-8A1.700 1.700 0 0 1 4.400 4.300zM8.400 7.400v5.200L12.700 10z",
            Wave => "M3 9v2M5.800 7v6M8.600 4.400v11.200M11.400 6.600v6.800M14.200 8.200v3.600M17 9.200v1.600",
            Note => "M8 14.500V5l7.400-1.700v9.400M6 12.900a1.900 1.900 0 1 0 0 3.800a1.900 1.900 0 0 0 0-3.800zM13.500 11.100a1.900 1.900 0 1 0 0 3.800a1.900 1.900 0 0 0 0-3.800z",
            People => "M7.500 4.300a2.500 2.500 0 1 0 0 5a2.500 2.500 0 0 0 0-5zM2.800 15.600c0-2.800 1.900-4.200 4.700-4.200s4.700 1.400 4.700 4.200zM13 4.700a2.400 2.400 0 0 1 0 4.300M14.300 11.500c2 .400 3.100 1.800 3.100 4.100h-2.300",
            Pin => "M6.800 3.200h6.400M8 3.200v5.100l-2.500 3.300h9L12 8.300v-5.100M10 11.600v5.400",
            Lock => "M10 2.700l6.300 2.300v4.500c0 3.800-2.500 6.500-6.300 7.800c-3.800-1.300-6.300-4-6.300-7.800V5zM7.700 9.300h4.600v3.500h-4.600zM8.500 9.300V8.100a1.500 1.500 0 0 1 3 0v1.200",
            Alert => "M10 2.900a7.100 7.100 0 1 0 0 14.200a7.100 7.100 0 0 0 0-14.200zM10 6.300v4.500M10 13.600v.100",
            Info => "M10 2.900a7.100 7.100 0 1 0 0 14.200a7.100 7.100 0 0 0 0-14.200zM10 9.300v4.500M10 6.400v.100",
            Scissors => "M5.300 3.600a2.100 2.100 0 1 0 0 4.200a2.100 2.100 0 0 0 0-4.200zM5.300 12.200a2.100 2.100 0 1 0 0 4.200a2.100 2.100 0 0 0 0-4.200zM7.100 6.900L16.700 13.600M7.100 13.100L16.700 6.400",
            Sparkles => "M8.300 5c.600 3.600 1.800 4.800 5.400 5.400c-3.600.600-4.800 1.800-5.400 5.400c-.600-3.600-1.800-4.800-5.400-5.400c3.600-.600 4.800-1.800 5.400-5.400zM14.900 3v3.200M13.300 4.600h3.200M15.400 14v2.600M14.100 15.300h2.600",
            Split => "M4.500 4h11A1.500 1.500 0 0 1 17 5.500v9a1.500 1.500 0 0 1-1.500 1.500h-11A1.500 1.500 0 0 1 3 14.500v-9A1.500 1.500 0 0 1 4.500 4zM7.700 4v12M12.300 4v12",
            Sun => "M10 6.800a3.200 3.200 0 1 0 0 6.400a3.200 3.200 0 0 0 0-6.400zM10 2.500v1.500M10 16v1.500M2.500 10h1.500M16 10h1.500M4.700 4.700l1.100 1.100M14.200 14.200l1.100 1.100M15.300 4.700l-1.100 1.100M5.800 14.200l-1.100 1.100",
            Moon => "M16.300 12.100A6.700 6.700 0 1 1 7.900 3.700a5.400 5.400 0 0 0 8.400 8.400z",
            Desktop => "M4.300 3.700h11.400A1.400 1.400 0 0 1 17.100 5.100v6.600a1.400 1.400 0 0 1-1.400 1.400h-11.400A1.400 1.400 0 0 1 2.900 11.700v-6.600A1.400 1.400 0 0 1 4.300 3.700zM8.700 13.100v3.200M11.300 13.100v3.200M7 16.500h6",
            Photo => "M4.500 4h11A1.500 1.500 0 0 1 17 5.500v9a1.500 1.500 0 0 1-1.500 1.500h-11A1.500 1.500 0 0 1 3 14.500v-9A1.500 1.500 0 0 1 4.500 4zM3.500 14l4-4 3 3 2-2 4 4M12.500 7.500h.100",
            Film => "M4.500 4h11A1.500 1.500 0 0 1 17 5.500v9a1.500 1.500 0 0 1-1.500 1.500h-11A1.500 1.500 0 0 1 3 14.500v-9A1.500 1.500 0 0 1 4.500 4zM6.500 4v12M13.500 4v12M3 8h3.500M3 12h3.500M13.500 8H17M13.500 12H17",
            Bin => "M4 6h12M8 6V4h4v2M5.500 6l.700 10h7.600l.700-10",
        }
    }
    fn solid(self) -> bool {
        matches!(self, Icon::Play | Icon::Stop | Icon::Starred)
    }
    fn width() -> f32 {
        1.55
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
    icons: HashMap<(Icon, u16), Slot>,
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
        } else if cfg!(target_os = "android") {
            vec!["/system/fonts/NotoSansCJK-Regular.ttc", "/system/fonts/NotoNaskhArabic-Regular.ttf", "/system/fonts/Roboto-Regular.ttf", "/system/fonts/NotoSansSymbols-Regular-Subsetted.ttf"]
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
    pub fn icon(&mut self, i: Icon, x: f32, y: f32, size: f32, out: &mut impl FnMut(Quad)) {
        let d = self.dpr;
        let key = (i, (size * d * 8.0) as u16);
        let slot = match self.icons.get(&key) {
            Some(s) => *s,
            None => {
                let k = size * d / 20.0;
                let path = i.path();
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
                // solid icons keep their round-cornered outline, which is softer
                let (mut px, mut p) = render(false);
                if i.solid() {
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
