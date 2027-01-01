//! What the program knows and does. How it looks is in `views` and `panel`; what takes time is in `work`.

use crate::gfx::{self, *};
use crate::store::{self, Entry, Look, Settings, first, now};
use crate::ui::*;
use crate::work::{self, Crew, Made, News, Wake};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, channel};
use wizlab_engine::images::Format;
use wizlab_engine::proc::{HALTED, Halt};
use wizlab_engine::recipe::*;
use wizlab_engine::video::Video;
use wizlab_engine::{DynamicImage, Policy, Res, download, files, privacy::Found, qr, update::Update};

/* ───────── tools ───────── */

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Tool {
    Recipes, Convert, Compress, Social, Mark, Resize, Crop, Turn, Split, Private, Rename, Gif, Video, Download, Qr,
}
pub const GROUPS: [(&str, &[Tool]); 4] = [
    ("Automatic", &[Tool::Recipes]),
    ("Images", &[Tool::Convert, Tool::Compress, Tool::Social, Tool::Mark, Tool::Resize, Tool::Crop, Tool::Turn, Tool::Split, Tool::Private, Tool::Rename]),
    ("Video", &[Tool::Gif, Tool::Video]),
    ("Web", &[Tool::Download, Tool::Qr]),
];
impl Tool {
    pub fn all() -> impl Iterator<Item = Tool> {
        GROUPS.iter().flat_map(|g| g.1.iter().copied())
    }
    /// name, what it is for, icon, colour, and what its button says
    pub fn about(self) -> (&'static str, &'static str, Icon, Rgb, &'static str) {
        const fn c(h: u32) -> Rgb {
            [(h >> 16 & 255) as f32 / 255.0, (h >> 8 & 255) as f32 / 255.0, (h & 255) as f32 / 255.0]
        }
        match self {
            Tool::Recipes => ("Recipes", "Several steps in one go, or a folder that works by itself", Icon::Recipe, c(0xff6655), "Run"),
            Tool::Convert => ("Convert", "PNG, JPEG, WebP, HEIC, ICNS and more", Icon::Convert, c(0xff8c5f), "Convert"),
            Tool::Compress => ("Compress", "Smaller files, or under a size that you choose", Icon::Compress, c(0xffa437), "Compress"),
            Tool::Social => ("Social Sizes", "Instagram, TikTok, Shopee and YouTube", Icon::Share, c(0xffca3a), "Make"),
            Tool::Mark => ("Watermark", "Your words or logo on every photo", Icon::Drop, c(0xcbd549), "Mark"),
            Tool::Resize => ("Resize", "Fewer pixels, same proportions", Icon::Resize, c(0x8cdaa2), "Resize"),
            Tool::Crop => ("Crop", "Square, portrait, wide or tall", Icon::Crop, c(0x5fca70), "Crop"),
            Tool::Turn => ("Rotate & Flip", "Quarter turns and mirrors", Icon::Rotate, c(0x2bc9b4), "Turn"),
            Tool::Split => ("Split", "One wide picture into carousel slides", Icon::Split, c(0x43b9ff), "Split"),
            Tool::Private => ("Remove Private Data", "GPS place, camera and date out of photos", Icon::Shield, c(0x5b90ff), "Clean"),
            Tool::Rename => ("Rename", "New names for many files at once", Icon::Tag, c(0x9db4c9), "Rename"),
            Tool::Gif => ("Video to GIF", "Cut a moment out and loop it", Icon::Film, c(0x9885ff), "Make GIF"),
            Tool::Video => ("Compress Video", "Trim, and fit under 16 MB for WhatsApp", Icon::Video, c(0xff85b4), "Compress"),
            Tool::Download => ("Media Downloader", "Videos and sound from almost any link", Icon::Download, c(0xff6655), "Download"),
            Tool::Qr => ("QR Code", "Link, WiFi or WhatsApp, with your logo", Icon::Qr, c(0xffa437), "Save"),
        }
    }
    pub fn name(self) -> &'static str {
        self.about().0
    }
    pub fn hue(self) -> Rgb {
        self.about().3
    }
    /// Tools whose work is a list of steps.
    pub fn is_recipe(self) -> bool {
        !matches!(self, Tool::Split | Tool::Private | Tool::Rename | Tool::Gif | Tool::Video | Tool::Download | Tool::Qr)
    }
    pub fn takes(self, video: bool) -> bool {
        match self {
            Tool::Gif | Tool::Video => video,
            Tool::Rename => true,
            Tool::Download | Tool::Qr => false,
            _ => !video,
        }
    }
    pub fn has_files(self) -> bool {
        !matches!(self, Tool::Download | Tool::Qr)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum View {
    Home,
    Tool(Tool),
    History,
    Settings,
}

/* ───────── what can be done ───────── */

/// Something that the person can change; most belong to the tool that is open.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Key {
    Find,
    Format, Quality, Most, MostKb, Names, First,
    Edge, EdgePx, Place, Fit, Ratio, At, Turns, MirrorX, MirrorY,
    MarkText, MarkSpot, MarkSize, MarkStrength, MarkDark,
    RecipeName, AtOnce, Watching,
    SplitBy, SplitCount, SplitWide, SplitPad, SplitJpeg,
    GifEdge, GifFps, GifForever,
    VidMost, VidMb, VidEdge, VidQuality, VidSound,
    Links, Kind, Lines, Subs, Playlist, Part, PartFrom, PartTo,
    QrKind, QrLink, QrWifi, QrPass, QrHidden, QrPhone, QrMessage, QrInk, QrRound,
    Look, Suffix, Updates,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Op {
    Nothing,
    Home, Open(Tool), History, Settings,
    Side, FlipLook, Find, ClearFind, Star(Tool),
    Add, Paste, Run, Clear, Reveal, Folder, OpenFolder, Quit,
    Choose(u32), Back, Next(bool), Remove(u32),
    Recipe(u8), NewRecipe, AskDropRecipe, DropRecipe, AddStep(u8), DropStep(u8), LiftStep(u8),
    PickLogo(u8), ClearLogo(u8), PickQrLogo, ClearQrLogo, CopyQr, PickWatch,
    PlayGif,
    AskClearHistory, ClearHistory, Report, Show(u32),
    CheckUpdate, Install, RenewTools,
    Undo,
    CloseSheet, QuitNow,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Act {
    /// glass: nothing behind it can be pressed
    Wall,
    /// an empty place: moves the window on a Mac
    Bar,
    Do(Op),
    /// step, what, and which choice
    Pick(u8, Key, u8),
    Flip(u8, Key),
    Slide(u8, Key),
    Type(u8, Key),
    Bump(u8, Key, bool),
    /// places that scroll
    List, Page, Panel,
    /// the line between before and after
    Compare,
    TrimFrom, TrimTo, TrimAll,
}

/// What the window is asked for.
#[derive(Clone, PartialEq, Debug)]
pub enum Want {
    Files(Ask),
    MoveWindow,
    ZoomWindow,
    FullScreen,
    Quit,
    Typing(bool),
    CopyText(String),
    CopyImage(u32, u32, Vec<u8>),
    Paste,
    Reveal(PathBuf),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ask {
    Files,
    Folder,
    Watch,
    Logo(u8),
    QrLogo,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Mods {
    pub shift: bool,
    pub cmd: bool,
    pub alt: bool,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Press {
    Char(char),
    Enter, Esc, Tab, Back, Delete, Left, Right, Up, Down, Home, End, PageUp, PageDown, Full, Other,
}

/* ───────── what is worked on ───────── */

#[derive(Clone, PartialEq, Debug)]
pub enum State {
    Idle,
    Waiting,
    /// 0..1, or less than 0 when nobody knows
    Busy(f32),
    Done(String, u64),
    Failed(String),
}
#[derive(Clone, Copy)]
pub struct Tex {
    pub id: u32,
    pub w: u32,
    pub h: u32,
}
pub struct Item {
    pub id: u32,
    pub path: PathBuf,
    pub video: bool,
    pub bytes: u64,
    pub w: u32,
    pub h: u32,
    pub img: Option<Arc<DynamicImage>>,
    pub tex: Option<Tex>,
    /// as it will be
    pub seen: Option<Tex>,
    pub bad: Option<String>,
    pub found: Option<Found>,
    pub clip: Option<Video>,
    pub cut: (f64, f64),
    pub state: State,
    pub out: Vec<PathBuf>,
}
pub struct Link {
    pub id: u32,
    pub url: String,
    pub title: String,
    pub place: Option<(u32, u32)>,
    pub busy: &'static str,
    pub note: String,
    pub state: State,
    pub out: Vec<PathBuf>,
}

/// The chosen picture or video, large.
#[derive(Default)]
pub struct Big {
    pub id: u32,
    pub before: Option<Tex>,
    pub after: Option<Tex>,
    /// true size in pixels and in bytes of what would be saved
    pub real: Option<(u32, u32, u64)>,
    pub bad: Option<String>,
    pub split: f32,
    pub strip: Vec<Option<Tex>>,
    pub head: f64,
    pub gif: Option<Play>,
    pub making: bool,
}
pub struct Play {
    pub frames: Vec<DynamicImage>,
    pub each: f64,
    pub size: u64,
    pub tex: Tex,
    pub at: usize,
    pub t0: f64,
}

pub struct Batch {
    pub halt: Halt,
    pub total: usize,
    pub done: usize,
    pub bad: usize,
    pub tool: Tool,
    pub last: Option<PathBuf>,
    pub before: u64,
    pub after: u64,
}

pub struct Toast {
    pub text: String,
    pub op: Option<(&'static str, Op)>,
    pub till: f64,
}
pub struct Sheet {
    pub title: String,
    pub text: String,
    pub yes: &'static str,
    pub no: &'static str,
    pub op: Op,
    pub danger: bool,
}

#[derive(Clone, Copy, Default)]
pub struct Geo {
    pub side: Rect,
    pub side_b: Rect,
    pub tabs: Rect,
    pub acts: Rect,
    pub panel: Rect,
    pub dock: Rect,
    /// where the page may put things
    pub page: Rect,
    pub title: f32,
}
pub struct Motion {
    pub side: Spring,
    pub panel: Spring,
    pub dock: Spring,
    pub tab: Spring,
    pub dark: Spring,
    pub toast: Spring,
    pub sheet: Spring,
    pub page: Spring,
    pub big: Spring,
    pub boot: Spring,
    pub drop: Spring,
    pub glow: Spring,
}
impl Motion {
    fn all(&mut self) -> [&mut Spring; 12] {
        [&mut self.side, &mut self.panel, &mut self.dock, &mut self.tab, &mut self.dark, &mut self.toast, &mut self.sheet, &mut self.page, &mut self.big, &mut self.boot, &mut self.drop, &mut self.glow]
    }
}

pub struct App {
    ui: Option<Box<Ui>>,
    pub set: Settings,
    pub w: f32,
    pub h: f32,
    /// the window's own buttons lie on the glass
    pub lights: bool,
    pub sys_dark: bool,
    pub sys_solid: bool,
    pub now: f64,
    pub need: u32,
    pub mo: Motion,
    pub g: Geo,
    pub mods: Mods,
    pub wants: Vec<Want>,

    pub view: View,
    pub tool: Tool,
    pub items: Vec<Item>,
    pub links: Vec<Link>,
    pub big: Option<Big>,
    pub batch: Option<Batch>,
    /// what the last batch came to, until something changes
    pub over: Option<(Tool, String, Option<PathBuf>)>,
    pub history: Vec<Entry>,
    history_saved: bool,

    pub scroll: [f32; 3],
    pub most: [f32; 3],
    pub fields: HashMap<(u8, Key), Field>,
    pub typing: Option<(u8, Key)>,
    pub segs: HashMap<(u8, Key), Spring>,
    pub pressed: Option<Act>,
    grab: (f32, f32),
    last_click: (f64, f32, f32),
    pub rest: f64,
    pub tip: bool,
    pub dropping: bool,
    pub toast: Option<Toast>,
    pub sheet: Option<Sheet>,
    pub update: Option<Update>,
    pub installing: Option<Halt>,
    gone_recipe: Option<(usize, Recipe)>,

    pub crew: Crew,
    news: Receiver<News>,
    /// what the small pictures were last made from, and when it changed
    asked: (Recipe, Tool, u64),
    changed: f64,
    still_no: Arc<AtomicU64>,
    watch: Option<(PathBuf, Halt)>,
    watched: usize,
    ids: u32,
    pub logo: Option<Tex>,
    pub qr: Option<Tex>,
    pub qr_img: Option<DynamicImage>,
    pub qr_bad: Option<String>,
    qr_asked: Option<(store::QrSet, u64)>,
    /// whether ffmpeg and yt-dlp are here
    pub helpers: (bool, bool),
    /// where the cards of the settings were drawn
    pub cards: Vec<(f32, f32)>,
}

/// Every QR colour is dark enough to be scanned.
pub const INKS: [(&str, [u8; 3]); 5] = [("Black", [17, 17, 19]), ("Blue", [26, 72, 190]), ("Green", [10, 102, 60]), ("Red", [176, 24, 30]), ("Violet", [94, 44, 176])];
pub const EDGES: [u32; 6] = [0, 3840, 2560, 1920, 1280, 800];
pub const MOSTS: [u64; 5] = [0, 200_000, 500_000, 1_000_000, 2_000_000];
pub const VID_MOSTS: [u64; 5] = [0, 8_000_000, 16_000_000, 25_000_000, 64_000_000];
pub const GIF_EDGES: [u32; 5] = [240, 320, 480, 640, 960];
pub const GIF_FPS: [u32; 5] = [8, 12, 15, 20, 24];
pub const LINES: [u32; 6] = [0, 2160, 1440, 1080, 720, 480];
pub const SUBS: [&str; 4] = ["", "ms", "en", "ms,en"];
pub const VID_EDGES: [u32; 5] = [0, 1920, 1280, 960, 640];

impl App {
    pub fn new(set: Settings, dpr: f32, bundled: bool, wake: Wake) -> App {
        let (line, news) = channel();
        let s = |v| Spring::new(v, 230.0, 0.82);
        let soft = |v| Spring::new(v, 170.0, 1.0);
        let mut a = App {
            ui: Some(Box::new(Ui::new(dpr, bundled))),
            w: 1200.0, h: 780.0, lights: false, sys_dark: false, sys_solid: false, now: 0.0, need: 3,
            mo: Motion { side: s(set.side as u8 as f32), panel: s(0.0), dock: s(0.0), tab: s(0.0), dark: soft(0.0), toast: s(0.0), sheet: s(0.0), page: soft(1.0), big: s(0.0), boot: soft(1.0), drop: soft(0.0), glow: soft(0.0) },
            g: Geo::default(), mods: Mods::default(), wants: vec![],
            view: View::Home, tool: Tool::Convert, items: vec![], links: vec![], big: None, batch: None, over: None, history: store::history(), history_saved: true,
            scroll: [0.0; 3], most: [0.0; 3], fields: HashMap::new(), typing: None, segs: HashMap::new(), pressed: None, grab: (0.0, 0.0), last_click: (-9.0, 0.0, 0.0), rest: 0.0, tip: false, dropping: false,
            toast: None, sheet: None, update: None, installing: None, gone_recipe: None,
            crew: Crew::new(line, wake), news, asked: (Recipe::default(), Tool::Recipes, 0), changed: -1.0, still_no: Default::default(), watch: None, watched: 0, ids: 1,
            logo: None, qr: None, qr_img: None, qr_bad: None, qr_asked: None, helpers: helpers(), cards: vec![], set,
        };
        a.set.recipe = a.set.recipe.min(a.set.recipes.len().saturating_sub(1));
        if let Ok(i) = wizlab_engine::images::svg(include_bytes!("../assets/flask.svg"), 320) {
            a.logo = Some(a.tex(&i));
        }
        a.apply_look(true);
        a.keep_watch();
        a
    }
    /// Asks for a newer version once a day.
    pub fn greet(&mut self) {
        if self.set.updates && now() > self.set.asked + 20 * 3600 {
            self.set.asked = now();
            self.crew.check(false);
        }
    }

    pub fn u(&mut self) -> &mut Ui {
        self.ui.as_mut().expect("not while drawing")
    }
    pub fn poke(&mut self) {
        self.need = self.need.max(2);
    }
    pub fn resize(&mut self, w: f32, h: f32) {
        (self.w, self.h) = (w, h);
        self.poke();
    }
    pub fn apply_look(&mut self, at_once: bool) {
        let dark = match self.set.look { Look::System => self.sys_dark, Look::Light => false, Look::Dark => true };
        self.mo.dark.to = dark as u8 as f32;
        if at_once {
            self.mo.dark.set(self.mo.dark.to);
        }
        self.poke();
    }
    /// Gives a picture to the graphics chip.
    fn tex(&mut self, i: &DynamicImage) -> Tex {
        self.ids += 1;
        let id = self.ids;
        self.put(id, i)
    }
    fn put(&mut self, id: u32, i: &DynamicImage) -> Tex {
        let (w, h) = (i.width(), i.height());
        let px = i.to_rgba8().into_raw();
        self.u().d.photos.push(gpu::Photo { id, w, h, px });
        Tex { id, w, h }
    }
    fn free(&mut self, t: Option<Tex>) {
        if let Some(t) = t {
            self.u().d.photos.retain(|p| p.id != t.id);
            self.u().d.gone.push(t.id);
        }
    }

    /* ───────── time ───────── */

    /// Moves everything on. True when there is a new picture to draw.
    pub fn step(&mut self, dt: f32) -> bool {
        while let Ok(n) = self.news.try_recv() {
            self.hear(n);
            self.poke();
        }
        self.follow();
        let has_panel = matches!(self.view, View::Tool(_));
        self.mo.panel.to = has_panel as u8 as f32;
        self.mo.dock.to = (has_panel || self.batch.is_some()) as u8 as f32;
        self.mo.tab.to = match self.view { View::History => 1.0, View::Settings => 2.0, _ => 0.0 };
        self.mo.side.to = self.side_on() as u8 as f32;
        self.mo.big.to = self.big.is_some() as u8 as f32;
        self.mo.drop.to = self.dropping as u8 as f32;
        self.mo.sheet.to = self.sheet.is_some() as u8 as f32;
        if self.toast.as_ref().is_some_and(|t| t.till < self.now) {
            self.mo.toast.to = 0.0;
            if self.mo.toast.still() {
                self.toast = None;
            }
        }
        let calm = self.u().calm;
        let mut busy = false;
        for s in self.mo.all() {
            busy |= s.step(dt, calm);
        }
        for s in self.segs.values_mut() {
            busy |= s.step(dt, calm);
        }
        busy |= self.u().step(dt);
        // a line that blinks, a ring that turns, a GIF that plays
        if let Some(k) = self.typing && let Some(f) = self.fields.get_mut(&k) {
            let was = f.blink < 0.55;
            f.blink = (f.blink + dt) % 1.1;
            busy |= was != (f.blink < 0.55);
        }
        busy |= self.batch.is_some() || self.installing.is_some() || self.items.iter().any(|i| i.img.is_none() && i.bad.is_none());
        let now = self.now;
        let mut shown = None;
        if let Some(b) = &mut self.big {
            busy |= b.making;
            if let Some(g) = &mut b.gif {
                let i = ((now - g.t0) / g.each) as usize % g.frames.len().max(1);
                if i != g.at {
                    g.at = i;
                    shown = Some((g.tex.id, g.frames[i].clone()));
                }
            }
        }
        if let Some((id, f)) = shown {
            self.put(id, &f);
            busy = true;
        }
        // a hint comes up when the pointer rests
        let tip = self.pressed.is_none() && self.now - self.rest > 0.7 && self.u().hot.is_some();
        if tip != self.tip {
            self.tip = tip;
            busy = true;
        }
        if busy {
            self.need = self.need.max(1);
        }
        let draw = self.need > 0;
        self.need = self.need.saturating_sub(1);
        draw
    }
    /// Something will happen by itself a little later, without anybody touching anything.
    pub fn waiting(&self) -> bool {
        self.changed >= 0.0 || self.toast.is_some() || self.typing.is_some() || self.big.as_ref().is_some_and(|b| b.gif.is_some()) || (!self.tip && self.now - self.rest < 0.9)
    }
    fn side_on(&self) -> bool {
        self.set.side && self.w > if matches!(self.view, View::Tool(_)) { 960.0 } else { 700.0 }
    }

    /// Small pictures and the large one are made anew when a choice changed.
    fn follow(&mut self) {
        let View::Tool(tool) = self.view else { return };
        if tool == Tool::Qr {
            return self.follow_qr();
        }
        if !tool.is_recipe() {
            return;
        }
        let r = self.rec().clone();
        if r != self.asked.0 || tool != self.asked.1 {
            self.asked = (r, tool, self.asked.2 + 1);
            self.crew.gen_now.store(self.asked.2, Relaxed);
            self.changed = self.now;
            if let Some(b) = &mut self.big {
                b.real = None;
            }
        }
        if self.changed >= 0.0 && self.now - self.changed > 0.12 {
            self.changed = -1.0;
            let no = self.asked.2;
            for i in &self.items {
                if let (false, Some(img)) = (i.video, &i.img) {
                    let k = img.width() as f32 / i.w.max(1) as f32;
                    self.crew.see(i.id, no, img.clone(), k, self.asked.0.clone());
                }
            }
            self.ask_real();
        }
    }
    fn ask_real(&mut self) {
        if let Some(b) = &mut self.big && let Some(i) = self.items.iter().find(|i| i.id == b.id && !i.video) && self.tool.is_recipe() && self.asked.1 == self.tool {
            (b.making, b.bad) = (true, None);
            self.crew.real(b.id, self.asked.2, i.path.clone(), self.asked.0.clone());
        }
    }
    fn follow_qr(&mut self) {
        if self.qr_asked.as_ref().is_none_or(|q| q.0 != self.set.qr) {
            let no = self.qr_asked.as_ref().map_or(1, |q| q.1 + 1);
            self.qr_asked = Some((self.set.qr.clone(), no));
            self.crew.qr(no, self.qr_now());
        }
    }
    pub fn qr_now(&self) -> qr::Qr {
        let q = &self.set.qr;
        let what = match q.kind {
            0 => qr::What::Link(q.link.clone()),
            1 => qr::What::Wifi(q.wifi.clone(), q.pass.clone(), q.hidden),
            _ => qr::What::WhatsApp(q.phone.clone(), q.message.clone()),
        };
        qr::Qr { what, logo: q.logo.clone(), ink: INKS[q.ink as usize % INKS.len()].1, round: q.round }
    }

    /* ───────── what the workers say ───────── */

    fn hear(&mut self, n: News) {
        match n {
            News::Opened(id, r) => {
                let Some(k) = self.items.iter().position(|i| i.id == id) else { return };
                match r {
                    Ok(o) => {
                        let t = self.tex(&o.img);
                        let no = self.asked.2;
                        let i = &mut self.items[k];
                        (i.w, i.h, i.found, i.tex) = (o.w, o.h, o.found, Some(t));
                        if let Some(v) = &o.clip {
                            i.cut = (0.0, v.secs);
                        }
                        i.clip = o.clip;
                        i.img = Some(o.img.clone());
                        if !i.video && matches!(self.view, View::Tool(t) if t.is_recipe()) {
                            self.crew.see(id, no, o.img.clone(), o.img.width() as f32 / o.w.max(1) as f32, self.asked.0.clone());
                        }
                        // one video alone is what the person wants to see
                        if self.items[k].video && matches!(self.view, View::Tool(Tool::Gif | Tool::Video)) && self.shown().count() == 1 {
                            self.choose(id);
                        }
                    }
                    Err(e) => {
                        self.items[k].bad = Some(e);
                    }
                }
            }
            News::Seen(id, no, r) if no == self.asked.2 => {
                let Some(k) = self.items.iter().position(|i| i.id == id) else { return };
                let old = self.items[k].seen.take();
                self.free(old);
                match r {
                    Ok(i) => {
                        let t = self.tex(&i);
                        self.items[k].seen = Some(t);
                        if self.items[k].state == State::Idle {
                            self.items[k].bad = None;
                        }
                    }
                    Err(e) => self.items[k].bad = Some(e),
                }
            }
            News::Large(id, i) if self.big.as_ref().is_some_and(|b| b.id == id) => {
                let t = self.tex(&i);
                let old = self.big.as_mut().and_then(|b| b.before.replace(t));
                self.free(old);
            }
            News::Real(id, no, r) if no == self.asked.2 && self.big.as_ref().is_some_and(|b| b.id == id) => {
                let r = r.map(|(i, w, h, size)| (self.tex(&i), (w, h, size)));
                let b = self.big.as_mut().unwrap();
                b.making = false;
                let old = match r {
                    Ok((t, real)) => {
                        (b.real, b.bad) = (Some(real), None);
                        b.after.replace(t)
                    }
                    Err(e) => {
                        b.bad = Some(e);
                        b.after.take()
                    }
                };
                self.free(old);
            }
            News::Strip(id, n, i) if self.big.as_ref().is_some_and(|b| b.id == id && n < b.strip.len()) => {
                let t = self.tex(&i);
                self.big.as_mut().unwrap().strip[n] = Some(t);
            }
            News::Still(id, i) if self.big.as_ref().is_some_and(|b| b.id == id) => {
                let t = self.tex(&i);
                let old = self.big.as_mut().and_then(|b| b.before.replace(t));
                self.free(old);
            }
            News::Gif(no, r) if no == self.still_no.load(Relaxed) => {
                let now = self.now;
                let play = match r {
                    Ok((frames, size, each)) if !frames.is_empty() => {
                        let tex = self.tex(&frames[0]);
                        Some(Play { frames, each, size, tex, at: 0, t0: now })
                    }
                    Ok(_) => None,
                    Err(e) => {
                        self.tell(e);
                        None
                    }
                };
                if let Some(b) = &mut self.big {
                    b.making = false;
                    b.gif = play;
                }
            }
            News::Qr(no, r) if self.qr_asked.as_ref().is_some_and(|q| q.1 == no) => {
                let old = self.qr.take();
                self.free(old);
                (self.qr_img, self.qr_bad) = (None, None);
                match r {
                    Ok(i) => {
                        self.qr = Some(self.tex(&i));
                        self.qr_img = Some(i);
                    }
                    Err(e) => self.qr_bad = Some(e),
                }
            }
            News::Begun(id) => self.mark(id, State::Busy(-1.0)),
            News::Part(id, t) => self.mark(id, State::Busy(t)),
            News::Done(id, r) => self.made(id, r),
            News::Link(id, n) => self.hear_link(id, n),
            News::LinkDone(id, r) => {
                let r = r.map(|files| Made { after: files.iter().map(|f| files::bytes(f)).sum(), note: if files.len() == 1 { files::name(&files[0]) } else { format!("{} files", files.len()) }, files });
                self.made(id, r);
            }
            News::Arrived(files) => {
                let Some(r) = self.set.recipes.get(self.set.watch_with).cloned() else { return };
                let Some(w) = self.set.watch.clone().filter(|_| self.set.watching) else { return };
                let mut save = work::save_to(&self.set, !r.out.names.trim().is_empty());
                save.folder = wizlab_engine::watch::outside(&w, &save.folder);
                let n = files.len();
                self.crew.arrived(files, self.watched, r, save);
                self.watched += n;
            }
            News::Watched(p, r) => {
                let before = files::bytes(&p);
                let name = self.set.recipes.get(self.set.watch_with).map_or(String::new(), |r| r.name.clone());
                match &r {
                    Ok(m) => self.tell_op(format!("“{}” was made by {name}", files::name(&p)), "Show", m.files.first().cloned()),
                    Err(e) => self.tell(format!("{}: {e}", files::name(&p))),
                }
                self.log(format!("Watched folder · {name}"), files::name(&p), &r, before);
                self.keep_history();
            }
            News::Update(asked, r) => match r {
                Ok(Some(u)) => {
                    let notes: String = u.notes.lines().filter(|l| !l.trim().is_empty()).take(6).map(|l| l.trim_start_matches(['#', '*', '-', ' '])).collect::<Vec<_>>().join("\n");
                    self.sheet = Some(Sheet {
                        title: format!("WizLab {} is ready", u.version),
                        text: format!("You have {}. It is a download of {}, and WizLab opens again by itself.{}{notes}", env!("CARGO_PKG_VERSION"), files::size(u.bytes), if notes.is_empty() { "" } else { "\n\n" }),
                        yes: "Update now", no: "Later", op: Op::Install, danger: false,
                    });
                    self.update = Some(u);
                }
                Ok(None) if asked => self.tell("WizLab is up to date."),
                Err(e) if asked => self.tell(e),
                _ => {}
            },
            News::Installed(r) => {
                self.installing = None;
                match r {
                    Ok(()) => self.close_down(),
                    Err(e) => self.tell(e),
                }
            }
            News::Said(s) => self.tell(s),
            _ => {} // an answer to something that was asked before
        }
    }
    fn hear_link(&mut self, id: u32, n: download::News) {
        let Some(l) = self.links.iter_mut().find(|l| l.id == id) else { return };
        use download::News as N;
        match n {
            N::Title(t) => {
                l.title = t;
                l.busy = "";
            }
            N::Progress(p) => l.state = State::Busy(p),
            N::Place(i, n) => l.place = Some((i, n)),
            N::Busy(s) => {
                l.busy = s;
                l.state = State::Busy(-1.0);
            }
            N::Saved(p) => l.out.push(p),
            N::Note(s) => l.note = s,
        }
    }
    fn mark(&mut self, id: u32, s: State) {
        if let Some(i) = self.items.iter_mut().find(|i| i.id == id) {
            i.state = s;
        } else if let Some(l) = self.links.iter_mut().find(|l| l.id == id) {
            l.state = s;
        }
    }
    /// One of a batch is finished.
    fn made(&mut self, id: u32, r: Res<Made>) {
        let tool = self.batch.as_ref().map_or(self.tool, |b| b.tool);
        let (mut from, mut before) = (String::new(), 0);
        let out = r.as_ref().map(|m| m.files.clone()).unwrap_or_default();
        let state = match &r {
            Ok(m) => State::Done(m.note.clone(), m.after),
            Err(e) if e == HALTED => State::Idle,
            Err(e) => State::Failed(e.clone()),
        };
        if let Some(i) = self.items.iter_mut().find(|i| i.id == id) {
            (from, before) = (files::name(&i.path), i.bytes);
            (i.state, i.out) = (state, out.clone());
        } else if let Some(l) = self.links.iter_mut().find(|l| l.id == id) {
            from = l.url.clone();
            (l.state, l.busy, l.out) = (state, "", out.clone());
        }
        let halted = matches!(&r, Err(e) if e == HALTED);
        if !halted {
            self.log(tool.name().into(), from, &r, before);
        }
        let Some(b) = &mut self.batch else { return };
        b.done += 1;
        if let Ok(m) = &r {
            b.last = m.files.first().cloned().or(b.last.take());
            (b.before, b.after) = (b.before + before, b.after + m.after);
        } else {
            b.bad += !halted as usize;
        }
        if b.done < b.total {
            return;
        }
        let b = self.batch.take().unwrap();
        self.keep_history();
        let good = b.total - b.bad;
        let text = if b.halt.load(Relaxed) {
            "Stopped".to_string()
        } else if b.bad > 0 {
            format!("{good} done, {} did not work", b.bad)
        } else {
            let less = if b.before > b.after && b.after > 0 && matches!(tool, Tool::Compress | Tool::Video | Tool::Recipes) { format!(", {} saved", files::size(b.before - b.after)) } else { String::new() };
            format!("{good} done{less}")
        };
        if b.last.is_some() && !matches!(self.view, View::Tool(t) if t == b.tool) {
            self.tell_op(format!("{}: {text}", b.tool.name()), "Show", b.last.clone());
        }
        self.over = Some((b.tool, text, b.last));
    }
    fn log(&mut self, tool: String, from: String, r: &Res<Made>, before: u64) {
        let e = match r {
            Ok(m) => Entry { when: now(), tool, from, to: m.files.first().cloned(), note: m.note.clone(), before, after: m.after },
            Err(e) => Entry { when: now(), tool, from, to: None, note: e.clone(), before, after: 0 },
        };
        self.history.insert(0, e);
        self.history.truncate(500);
        self.history_saved = false;
    }
    fn keep_history(&mut self) {
        if !self.history_saved {
            store::save_history(&self.history);
            self.history_saved = true;
        }
    }

    pub fn tell(&mut self, s: impl Into<String>) {
        self.toast = Some(Toast { text: s.into(), op: None, till: self.now + 4.5 });
        self.mo.toast.to = 1.0;
        self.poke();
    }
    fn tell_op(&mut self, s: String, label: &'static str, p: Option<PathBuf>) {
        self.tell(s);
        if let (Some(t), Some(p)) = (&mut self.toast, p) {
            t.op = Some((label, Op::Reveal));
            self.over = Some((self.tool, String::new(), Some(p)));
        }
    }

    /* ───────── files ───────── */

    pub fn shown(&self) -> impl Iterator<Item = &Item> {
        let t = self.tool;
        self.items.iter().filter(move |i| t.takes(i.video))
    }
    /// Takes in files, and everything in folders.
    pub fn add(&mut self, list: Vec<PathBuf>) {
        let mut all = vec![];
        for p in list {
            collect(&p, 0, &mut all);
        }
        let (n, had, there) = (all.len(), self.items.len(), self.view == View::Tool(Tool::Recipes));
        // on the first page, the files say which tool is meant
        if !matches!(self.view, View::Tool(t) if t.has_files()) && n > 0 {
            let video = all.iter().filter(|p| files::is_video(p)).count() * 2 > n;
            self.run(Op::Open(if video { Tool::Video } else if self.tool.has_files() && self.tool.takes(false) { self.tool } else { Tool::Convert }));
        }
        let mut other = 0;
        for p in all {
            let video = files::is_video(&p);
            if self.items.iter().any(|i| i.path == p) {
                continue;
            }
            other += !self.tool.takes(video) as usize;
            self.ids += 1;
            let id = self.ids;
            self.crew.open(id, p.clone(), video);
            self.items.push(Item { id, bytes: files::bytes(&p), path: p, video, w: 0, h: 0, img: None, tex: None, seen: None, bad: None, found: None, clip: None, cut: (0.0, 0.0), state: State::Idle, out: vec![] });
        }
        let new = self.items.len() - had;
        self.over = None;
        if n == 0 {
            self.tell("There are no pictures or videos in that.");
        } else if new == 0 {
            self.tell("These files are here already.");
        } else if other == new {
            self.tell(if self.tool.takes(true) { "This tool works with videos. The photos are kept for the other tools." } else { "This tool works with photos. The videos are kept for the other tools." });
        }
        if new > other && there && self.set.at_once && self.batch.is_none() && !self.rec().steps.is_empty() {
            self.run(Op::Run);
        }
        self.poke();
    }
    pub fn dropped(&mut self, list: Vec<PathBuf>) {
        self.dropping = false;
        if self.view == View::Tool(Tool::Qr) {
            if let Some(p) = list.into_iter().find(|p| files::is_image(p)) {
                self.set.qr.logo = Some(p);
            }
        } else if self.sheet.is_none() {
            self.add(list);
        }
        self.poke();
    }
    pub fn add_links(&mut self, s: &str) -> usize {
        let new: Vec<String> = download::links(s).into_iter().filter(|u| !self.links.iter().any(|l| l.url == *u && !matches!(l.state, State::Done(..)))).collect();
        for url in &new {
            self.ids += 1;
            self.links.push(Link { id: self.ids, url: url.clone(), title: String::new(), place: None, busy: "", note: String::new(), state: State::Idle, out: vec![] });
        }
        if !new.is_empty() {
            self.over = None;
        }
        new.len()
    }
    /// A picture or words from the clipboard.
    pub fn pasted(&mut self, text: Option<String>, img: Option<DynamicImage>) {
        if let Some(k) = self.typing {
            let Some(t) = text else { return };
            if k.1 == Key::Links && self.add_links(&t) > 0 {
                return self.end_typing();
            }
            return self.text(t.lines().next().unwrap_or(""));
        }
        if let Some(i) = img {
            // kept beside the settings until the program ends, because every tool works with files
            let dir = std::env::temp_dir().join("WizLab pasted");
            let _ = std::fs::create_dir_all(&dir);
            let save = Policy { folder: dir, suffix: String::new() };
            let mut d = std::io::Cursor::new(vec![]);
            match i.write_to(&mut d, image::ImageFormat::Png).map_err(|e| e.to_string()).and_then(|_| save.save(d.get_ref(), "Pasted image", "png")) {
                Ok(p) => self.add(vec![p]),
                Err(e) => self.tell(e),
            }
        } else if let Some(t) = text {
            let n = self.add_links(&t);
            if n == 0 {
                self.tell("There is no picture or link to paste.");
            } else {
                self.run(Op::Open(Tool::Download));
            }
        }
    }
    fn remove(&mut self, id: u32) {
        if let Some(k) = self.items.iter().position(|i| i.id == id) {
            let i = self.items.remove(k);
            self.free(i.tex);
            self.free(i.seen);
        }
        self.links.retain(|l| l.id != id);
        if self.big.as_ref().is_some_and(|b| b.id == id) {
            self.unchoose();
        }
    }
    pub fn choose(&mut self, id: u32) {
        self.unchoose();
        let Some(i) = self.items.iter().find(|i| i.id == id) else { return };
        let mut b = Big { id, split: 0.5, ..Default::default() };
        if let Some(v) = i.clip.clone() {
            b.strip = vec![None; 12];
            b.head = i.cut.0;
            self.crew.strip(id, v.clone(), 12);
            self.big = Some(b);
            self.still(id, v, 0.0);
        } else if !i.video {
            self.crew.large(id, i.path.clone());
            self.big = Some(b);
            self.ask_real();
        }
        self.scroll[1] = 0.0;
    }
    fn still(&mut self, id: u32, v: Video, at: f64) {
        let no = self.still_no.fetch_add(1, Relaxed) + 1;
        self.crew.still(id, v, at, no, self.still_no.clone());
        if let Some(b) = &mut self.big {
            (b.head, b.making) = (at, false);
            let g = b.gif.take().map(|g| g.tex);
            self.free(g);
        }
    }
    pub fn unchoose(&mut self) {
        if let Some(b) = self.big.take() {
            for t in [b.before, b.after, b.gif.map(|g| g.tex)].into_iter().chain(b.strip) {
                self.free(t);
            }
        }
    }

    /* ───────── commands ───────── */

    fn go(&mut self, v: View) {
        if v == self.view {
            return;
        }
        self.end_typing();
        self.unchoose();
        self.helpers = helpers();
        if let View::Tool(t) = v {
            if t != self.tool && self.batch.is_none() {
                // what one tool made says nothing about the next
                for i in &mut self.items {
                    i.state = State::Idle;
                    i.out.clear();
                }
                self.over = None;
            }
            self.tool = t;
            self.scroll[2] = 0.0;
        }
        self.view = v;
        self.scroll[1] = 0.0;
        self.segs.clear();
        self.mo.page.set(0.0);
        self.mo.page.to = 1.0;
        self.follow();
        if matches!(v, View::Tool(Tool::Gif | Tool::Video)) && self.shown().count() == 1 {
            let one = self.shown().find(|i| i.clip.is_some()).map(|i| i.id);
            one.into_iter().for_each(|i| self.choose(i));
        }
    }
    /// The recipe of the tool that is open.
    pub fn rec(&mut self) -> &mut Recipe {
        if self.tool == Tool::Recipes {
            if self.set.recipes.is_empty() {
                self.set.recipes.push(Recipe { name: "My recipe".into(), ..Default::default() });
            }
            self.set.recipe = self.set.recipe.min(self.set.recipes.len() - 1);
            return &mut self.set.recipes[self.set.recipe];
        }
        self.set.tools.entry(self.tool).or_insert_with(|| first(self.tool))
    }

    pub fn run(&mut self, op: Op) {
        self.poke();
        if self.sheet.is_some() && !matches!(op, Op::CloseSheet | Op::Install | Op::QuitNow | Op::DropRecipe | Op::ClearHistory | Op::Quit) {
            return;
        }
        match op {
            Op::Nothing => {}
            Op::Home => self.go(View::Home),
            Op::Open(t) => self.go(View::Tool(t)),
            Op::History => self.go(View::History),
            Op::Settings => self.go(View::Settings),
            Op::Side => {
                self.set.side = !self.set.side;
                if self.set.side && !self.side_on() {
                    self.tell("Make the window wider to see the list beside a tool.");
                }
            }
            Op::FlipLook => {
                self.set.look = if self.mo.dark.to > 0.5 { Look::Light } else { Look::Dark };
                self.apply_look(false);
            }
            Op::Find => {
                self.set.side = true;
                if self.side_on() {
                    self.type_in((0, Key::Find));
                }
            }
            Op::ClearFind => {
                self.fields.remove(&(0, Key::Find));
                self.end_typing();
            }
            Op::Star(t) => {
                if self.set.stars.contains(&t) { self.set.stars.retain(|s| *s != t) } else { self.set.stars.push(t) }
            }
            Op::Add => self.wants.push(Want::Files(Ask::Files)),
            Op::Folder => self.wants.push(Want::Files(Ask::Folder)),
            Op::Paste => self.wants.push(Want::Paste),
            Op::OpenFolder => {
                let _ = std::fs::create_dir_all(&self.set.folder);
                self.wants.push(Want::Reveal(self.set.folder.clone()));
            }
            Op::Reveal => {
                let p = self.over.as_ref().and_then(|o| o.2.clone()).unwrap_or(self.set.folder.clone());
                self.wants.push(Want::Reveal(p));
            }
            Op::Show(id) => {
                let p = if matches!(self.view, View::History) { self.history.get(id as usize).and_then(|e| e.to.clone()) } else { self.items.iter().find(|i| i.id == id).map(|i| &i.out).or_else(|| self.links.iter().find(|l| l.id == id).map(|l| &l.out)).and_then(|o| o.first().cloned()) };
                match p {
                    Some(p) if p.exists() => self.wants.push(Want::Reveal(p)),
                    Some(_) => self.tell("This file was moved or deleted."),
                    None => {}
                }
            }
            Op::Run => self.start(),
            Op::Clear => {
                if self.batch.is_some() {
                    return self.tell("Stop the work first.");
                }
                self.unchoose();
                let ids: Vec<u32> = if self.tool == Tool::Download { self.links.iter().map(|l| l.id).collect() } else { self.shown().map(|i| i.id).collect() };
                ids.into_iter().for_each(|i| self.remove(i));
                self.over = None;
            }
            Op::Remove(id) => {
                let busy = self.items.iter().find(|i| i.id == id).map(|i| &i.state).or_else(|| self.links.iter().find(|l| l.id == id).map(|l| &l.state)).is_some_and(|s| matches!(s, State::Busy(_) | State::Waiting));
                if !busy {
                    self.remove(id);
                }
            }
            Op::Choose(id) => self.choose(id),
            Op::Back => self.unchoose(),
            Op::Next(fwd) => {
                let ids: Vec<u32> = self.shown().filter(|i| i.img.is_some()).map(|i| i.id).collect();
                if let Some(k) = self.big.as_ref().and_then(|b| ids.iter().position(|i| *i == b.id)) {
                    let n = ids.len();
                    self.choose(ids[(k + if fwd { 1 } else { n - 1 }) % n]);
                }
            }
            Op::Recipe(i) => {
                self.end_typing();
                self.set.recipe = i as usize;
                self.scroll[2] = 0.0;
                self.segs.clear();
            }
            Op::NewRecipe => {
                self.end_typing();
                if self.set.recipes.len() >= 40 {
                    return self.tell("There is room for 40 recipes.");
                }
                let n = (1..).map(|n| if n == 1 { "New recipe".to_string() } else { format!("New recipe {n}") }).find(|n| !self.set.recipes.iter().any(|r| r.name == *n)).unwrap();
                self.set.recipes.push(Recipe { name: n, steps: vec![Step::Resize(1920)], out: Out { format: Some(Format::WebP), ..Default::default() } });
                self.set.recipe = self.set.recipes.len() - 1;
                self.segs.clear();
            }
            Op::AskDropRecipe => {
                let n = self.rec().name.clone();
                let on = self.set.watching && self.set.watch_with == self.set.recipe;
                self.sheet = Some(Sheet { title: format!("Delete “{n}”?"), text: format!("The recipe goes away; your pictures stay.{}", if on { " The watched folder stops too." } else { "" }), yes: "Delete", no: "Keep", op: Op::DropRecipe, danger: true });
            }
            Op::DropRecipe => {
                self.sheet = None;
                let k = self.set.recipe;
                if k < self.set.recipes.len() {
                    self.gone_recipe = Some((k, self.set.recipes.remove(k)));
                    if self.set.watch_with == k {
                        self.set.watching = false;
                    }
                    if self.set.watch_with > k {
                        self.set.watch_with -= 1;
                    }
                    self.set.recipe = k.saturating_sub(1);
                    self.keep_watch();
                    self.segs.clear();
                    self.tell("The recipe was deleted.");
                    self.toast.as_mut().unwrap().op = Some(("Undo", Op::Undo));
                }
            }
            Op::Undo => {
                if let Some((k, r)) = self.gone_recipe.take() {
                    let k = k.min(self.set.recipes.len());
                    self.set.recipes.insert(k, r);
                    self.set.recipe = k;
                    if self.set.watch_with >= k && self.set.recipes.len() > 1 {
                        self.set.watch_with += 1;
                    }
                    self.toast = None;
                    self.segs.clear();
                }
            }
            Op::AddStep(k) => {
                let s = match k {
                    0 => Step::Resize(1920),
                    1 => Step::Social { to: 0, fit: Fit::Fill },
                    2 => Step::Crop { ratio: 0, at: 0.5 },
                    3 => Step::Turn { turns: 1, x: false, y: false },
                    _ => Step::Mark(Mark::default()),
                };
                if self.rec().steps.len() < 12 {
                    self.rec().steps.push(s);
                }
            }
            Op::DropStep(k) | Op::LiftStep(k) => {
                self.end_typing();
                let s = &mut self.rec().steps;
                let k = k as usize;
                if k < s.len() {
                    if matches!(op, Op::DropStep(_)) { drop(s.remove(k)) } else if k > 0 { s.swap(k, k - 1) }
                }
                self.segs.clear();
            }
            Op::PickLogo(k) => self.wants.push(Want::Files(Ask::Logo(k))),
            Op::ClearLogo(k) => {
                if let Some(Step::Mark(m)) = self.rec().steps.get_mut(k as usize) {
                    m.logo = None;
                }
            }
            Op::PickQrLogo => self.wants.push(Want::Files(Ask::QrLogo)),
            Op::ClearQrLogo => self.set.qr.logo = None,
            Op::CopyQr => {
                if let Some(i) = &self.qr_img {
                    self.wants.push(Want::CopyImage(i.width(), i.height(), i.to_rgba8().into_raw()));
                    self.tell("The QR code is on the clipboard.");
                }
            }
            Op::PickWatch => self.wants.push(Want::Files(Ask::Watch)),
            Op::PlayGif => {
                let Some(b) = &mut self.big else { return };
                if b.gif.is_some() {
                    let t = b.gif.take().map(|g| g.tex);
                    return self.free(t);
                }
                let id = b.id;
                let Some((v, (from, to))) = self.items.iter().find(|i| i.id == id).and_then(|i| Some((i.clip.clone()?, i.cut))) else { return };
                let to = to.min(from + wizlab_engine::video::LONGEST);
                let no = self.still_no.fetch_add(1, Relaxed) + 1;
                self.crew.gif(no, v, work::gif_plan(&self.set, from, to));
                self.big.as_mut().unwrap().making = true;
            }
            Op::AskClearHistory => self.sheet = Some(Sheet { title: "Clear the history?".into(), text: "Only the list goes away. The files that were made stay where they are.".into(), yes: "Clear", no: "Keep", op: Op::ClearHistory, danger: true }),
            Op::ClearHistory => {
                self.sheet = None;
                self.history.clear();
                store::save_history(&self.history);
            }
            Op::Report => self.report(),
            Op::CheckUpdate => {
                self.set.asked = now();
                self.tell("Looking for a newer version…");
                self.crew.check(true);
            }
            Op::Install => {
                self.sheet = None;
                if self.batch.is_some() {
                    return self.tell("WizLab can update when the work is finished.");
                }
                if let (Some(u), None) = (self.update.clone(), &self.installing) {
                    let halt = Halt::default();
                    self.installing = Some(halt.clone());
                    self.crew.install(u, halt);
                    self.tell("The update is being downloaded…");
                    self.toast.as_mut().unwrap().till = self.now + 600.0;
                }
            }
            Op::RenewTools => {
                self.tell("Updating the downloader…");
                self.crew.renew();
            }
            Op::CloseSheet => self.sheet = None,
            Op::Quit if self.batch.is_some() => self.sheet = Some(Sheet { title: "Stop the work and quit?".into(), text: "What is finished is kept. The rest is not made.".into(), yes: "Quit", no: "Go on", op: Op::QuitNow, danger: true }),
            Op::Quit | Op::QuitNow => self.close_down(),
        }
        self.follow();
    }
    pub fn close_down(&mut self) {
        if let Some(b) = &self.batch {
            b.halt.store(true, Relaxed);
        }
        if let Some((_, h)) = self.watch.take() {
            h.store(true, Relaxed);
        }
        self.set.save();
        store::save_history(&self.history);
        self.wants.push(Want::Quit);
    }

    /// The white button: begins the work, or ends it.
    fn start(&mut self) {
        if let Some(b) = &self.batch {
            b.halt.store(true, Relaxed);
            return;
        }
        let View::Tool(tool) = self.view else { return };
        self.end_typing();
        self.toast = None;
        let halt = Halt::default();
        let n = match tool {
            Tool::Qr => {
                let Some(i) = &self.qr_img else { return self.tell(self.qr_bad.clone().unwrap_or("Type something first.".into())) };
                let r = wizlab_engine::images::encode(i, Format::Png, 100).and_then(|(d, e)| {
                    let n = d.len() as u64;
                    let name = match self.set.qr.kind { 0 => "QR link".to_string(), 1 => format!("QR WiFi {}", self.set.qr.wifi), _ => "QR WhatsApp".into() };
                    Ok(Made { files: vec![Policy { folder: self.set.folder.clone(), suffix: String::new() }.save(&d, &name, e)?], after: n, note: "PNG".into() })
                });
                match &r {
                    Ok(m) => self.over = Some((tool, "Saved".into(), m.files.first().cloned())),
                    Err(e) => self.tell(e.clone()),
                }
                self.log(tool.name().into(), "QR code".into(), &r, 0);
                return self.keep_history();
            }
            Tool::Download => {
                if let Some(t) = self.fields.get(&(0, Key::Links)).map(|f| f.text.clone()) {
                    self.add_links(&t);
                    self.fields.remove(&(0, Key::Links));
                }
                if let Some((a, b)) = self.set.how.part && b <= a {
                    return self.tell("The end of the part has to come after its beginning.");
                }
                let mut list = vec![];
                for l in self.links.iter_mut().filter(|l| !matches!(l.state, State::Done(..))) {
                    (l.state, l.place, l.busy) = (State::Waiting, None, "");
                    l.note.clear();
                    list.push((l.id, l.url.clone()));
                }
                let n = list.len();
                if n == 0 {
                    return self.tell("Paste a link first.");
                }
                let save = Policy { folder: self.set.folder.clone(), suffix: String::new() };
                self.crew.fetch(list, self.set.how.clone(), save, halt.clone());
                n
            }
            _ => {
                if tool == Tool::Recipes && self.rec().steps.is_empty() && self.rec().out.format.is_none() && self.rec().out.most == 0 && self.rec().out.names.is_empty() {
                    return self.tell("This recipe does nothing yet. Add a step.");
                }
                let r = if tool.is_recipe() || tool == Tool::Rename { self.rec().clone() } else { Recipe::default() };
                let again = self.shown().all(|i| matches!(i.state, State::Done(..)));
                let mut list = vec![];
                for i in self.items.iter_mut().filter(|i| tool.takes(i.video) && (again || !matches!(i.state, State::Done(..)))) {
                    // one that could not be opened says so already
                    if i.bad.is_some() && i.img.is_none() {
                        continue;
                    }
                    let mut cut = i.cut;
                    if tool == Tool::Gif {
                        cut.1 = cut.1.min(cut.0 + wizlab_engine::video::LONGEST);
                    }
                    if i.video && i.clip.is_none() && tool != Tool::Rename {
                        continue;
                    }
                    i.state = State::Waiting;
                    list.push((i.id, i.path.clone(), i.clip.clone(), cut));
                }
                let n = list.len();
                if n == 0 {
                    return self.tell(if self.shown().count() == 0 { if tool.takes(false) { "Add pictures first." } else { "Add a video first." } } else { "The files are still being opened." });
                }
                self.crew.batch(tool, list, self.set.clone(), r, halt.clone());
                n
            }
        };
        self.over = None;
        self.batch = Some(Batch { halt, total: n, done: 0, bad: 0, tool, last: None, before: 0, after: 0 });
    }

    /// The history as a table for a spreadsheet.
    fn report(&mut self) {
        let q = |s: &str| {
            // a spreadsheet must not take a file's name for a formula
            let s = if s.starts_with(['=', '+', '-', '@']) { format!("'{s}") } else { s.to_string() };
            format!("\"{}\"", s.replace('"', "\"\""))
        };
        let mut s = String::from("\u{feff}Tool,Original,Result,Details,Size before,Size after\r\n");
        for e in &self.history {
            s += &format!("{},{},{},{},{},{}\r\n", q(&e.tool), q(&e.from), q(&e.to.as_ref().map_or(String::new(), |p| p.display().to_string())), q(&e.note), e.before, e.after);
        }
        match (Policy { folder: self.set.folder.clone(), suffix: String::new() }).save(s.as_bytes(), "WizLab report", "csv") {
            Ok(p) => self.tell_op("The report was saved.".into(), "Show", Some(p)),
            Err(e) => self.tell(e),
        }
    }

    pub fn picked(&mut self, ask: Ask, list: Vec<PathBuf>) {
        let Some(p) = list.first().cloned() else { return };
        match ask {
            Ask::Files => self.add(list),
            Ask::Folder => self.set.folder = p,
            Ask::Watch => {
                self.set.watch = Some(p);
                (self.set.watching, self.set.watch_with) = (true, self.set.recipe);
                self.keep_watch();
            }
            Ask::Logo(k) => {
                if let Some(Step::Mark(m)) = self.rec().steps.get_mut(k as usize) {
                    m.logo = Some(p);
                }
            }
            Ask::QrLogo => self.set.qr.logo = Some(p),
        }
        self.poke();
    }
    /// Begins or ends looking at the folder, as the settings say.
    pub fn keep_watch(&mut self) {
        let want = self.set.watch.clone().filter(|_| self.set.watching);
        if self.watch.as_ref().map(|w| &w.0) != want.as_ref() {
            if let Some((_, h)) = self.watch.take() {
                h.store(true, Relaxed);
            }
            if let Some(p) = want {
                if !p.is_dir() {
                    self.set.watching = false;
                    return self.tell("The watched folder is gone. Choose it again in the recipe.");
                }
                let h = Halt::default();
                self.crew.watch(p.clone(), h.clone());
                self.watch = Some((p, h));
            }
        }
    }

    /* ───────── choices ───────── */

    pub fn pick_of(&mut self, st: u8, k: Key) -> usize {
        let at = |list: &[u32], v: u32| list.iter().position(|x| *x == v).unwrap_or(99);
        let s = &self.set;
        match k {
            Key::SplitBy => s.split.2 as usize,
            Key::SplitPad => !s.split.3 as usize,
            Key::SplitJpeg => s.split.4 as usize,
            Key::GifEdge => at(&GIF_EDGES, s.gif.0),
            Key::GifFps => at(&GIF_FPS, s.gif.1),
            Key::VidMost => VID_MOSTS.iter().position(|v| *v == s.video.0).unwrap_or(99),
            Key::VidEdge => at(&VID_EDGES, s.video.1),
            Key::Kind => download::Kind::ALL.iter().position(|v| *v == s.how.kind).unwrap_or(0),
            Key::Lines => at(&LINES, s.how.lines),
            Key::Subs => SUBS.iter().position(|v| *v == s.how.subs).unwrap_or(0),
            Key::QrKind => s.qr.kind as usize,
            Key::QrInk => s.qr.ink as usize,
            Key::QrRound => s.qr.round as usize,
            Key::Look => s.look as usize,
            _ => {
                let out = self.rec().out.clone();
                match (k, self.rec().steps.get(st as usize)) {
                    (Key::Format, _) => match out.format { None => 0, Some(Format::Auto) => 1, Some(f) => 2 + Format::all().iter().position(|x| *x == f).unwrap_or(0) },
                    (Key::Most, _) => MOSTS.iter().position(|v| *v == out.most).unwrap_or(99),
                    (Key::Edge, Some(Step::Resize(e))) => at(&EDGES, *e),
                    (Key::Place, Some(Step::Social { to, .. })) => *to as usize,
                    (Key::Fit, Some(Step::Social { fit, .. })) => *fit as usize,
                    (Key::Ratio, Some(Step::Crop { ratio, .. })) => *ratio as usize,
                    (Key::At, Some(Step::Crop { at, .. })) => (*at * 2.0).round() as usize,
                    (Key::Turns, Some(Step::Turn { turns, .. })) => *turns as usize,
                    (Key::MarkSpot, Some(Step::Mark(m))) => m.place as usize,
                    (Key::MarkDark, Some(Step::Mark(m))) => m.dark as usize,
                    _ => 99,
                }
            }
        }
    }
    fn pick(&mut self, st: u8, k: Key, i: usize) {
        let s = &mut self.set;
        match k {
            Key::SplitBy => s.split.2 = i == 1,
            Key::SplitPad => s.split.3 = i == 0,
            Key::SplitJpeg => s.split.4 = i == 1,
            Key::GifEdge => s.gif.0 = GIF_EDGES[i],
            Key::GifFps => s.gif.1 = GIF_FPS[i],
            Key::VidMost => s.video.0 = VID_MOSTS[i],
            Key::VidEdge => s.video.1 = VID_EDGES[i],
            Key::Kind => s.how.kind = download::Kind::ALL[i],
            Key::Lines => s.how.lines = LINES[i],
            Key::Subs => s.how.subs = SUBS[i].into(),
            Key::QrKind => s.qr.kind = i as u8,
            Key::QrInk => s.qr.ink = i as u8,
            Key::QrRound => s.qr.round = i == 1,
            Key::Look => {
                s.look = [Look::System, Look::Light, Look::Dark][i];
                self.apply_look(false);
            }
            Key::Format => self.rec().out.format = match i { 0 => None, 1 => Some(Format::Auto), _ => Some(Format::all()[i - 2]) },
            Key::Most => self.rec().out.most = MOSTS[i],
            _ => match (k, self.rec().steps.get_mut(st as usize)) {
                (Key::Edge, Some(Step::Resize(e))) => *e = EDGES[i],
                (Key::Place, Some(Step::Social { to, .. })) => *to = i as u8,
                (Key::Fit, Some(Step::Social { fit, .. })) => *fit = [Fit::Fill, Fit::White, Fit::Blur][i],
                (Key::Ratio, Some(Step::Crop { ratio, .. })) => *ratio = i as u8,
                (Key::At, Some(Step::Crop { at, .. })) => *at = i as f32 / 2.0,
                (Key::Turns, Some(Step::Turn { turns, .. })) => *turns = i as u8,
                (Key::MarkSpot, Some(Step::Mark(m))) => m.place = i as u8,
                (Key::MarkDark, Some(Step::Mark(m))) => m.dark = i == 1,
                _ => {}
            },
        }
        // a field that shows the same value is filled anew
        if let Some(t) = self.typing && matches!(t.1, Key::EdgePx | Key::MostKb | Key::VidMb) {
            self.end_typing();
        }
        if matches!(k, Key::GifEdge | Key::GifFps) && let Some(b) = &mut self.big {
            let g = b.gif.take().map(|g| g.tex);
            self.free(g);
        }
    }
    pub fn flag(&mut self, st: u8, k: Key) -> bool {
        match k {
            Key::AtOnce => self.set.at_once,
            Key::Watching => self.set.watching && self.set.watch_with == self.set.recipe,
            Key::GifForever => self.set.gif.2,
            Key::VidSound => self.set.video.2,
            Key::Playlist => self.set.how.playlist,
            Key::Part => self.set.how.part.is_some(),
            Key::QrHidden => self.set.qr.hidden,
            Key::Updates => self.set.updates,
            _ => match (k, self.rec().steps.get(st as usize)) {
                (Key::MirrorX, Some(Step::Turn { x, .. })) => *x,
                (Key::MirrorY, Some(Step::Turn { y, .. })) => *y,
                _ => false,
            },
        }
    }
    fn flip(&mut self, st: u8, k: Key) {
        match k {
            Key::AtOnce => self.set.at_once = !self.set.at_once,
            Key::Watching => {
                let on = self.flag(st, k);
                if !on && self.set.watch.is_none() {
                    return self.wants.push(Want::Files(Ask::Watch));
                }
                (self.set.watching, self.set.watch_with) = (!on, self.set.recipe);
                self.keep_watch();
            }
            Key::GifForever => self.set.gif.2 = !self.set.gif.2,
            Key::VidSound => self.set.video.2 = !self.set.video.2,
            Key::Playlist => self.set.how.playlist = !self.set.how.playlist,
            Key::Part => self.set.how.part = if self.set.how.part.is_some() { None } else { Some((0.0, 30.0)) },
            Key::QrHidden => self.set.qr.hidden = !self.set.qr.hidden,
            Key::Updates => self.set.updates = !self.set.updates,
            _ => match (k, self.rec().steps.get_mut(st as usize)) {
                (Key::MirrorX, Some(Step::Turn { x, .. })) => *x = !*x,
                (Key::MirrorY, Some(Step::Turn { y, .. })) => *y = !*y,
                _ => {}
            },
        }
    }
    pub fn level(&mut self, st: u8, k: Key) -> f32 {
        match (k, st) {
            (Key::Quality, _) => (self.rec().out.quality as f32 - 10.0) / 90.0,
            (Key::VidQuality, _) => self.set.video.3,
            (Key::MarkSize, _) => self.mark_of(st).map_or(0.0, |m| m.size),
            (Key::MarkStrength, _) => self.mark_of(st).map_or(0.0, |m| m.strength),
            _ => 0.0,
        }
    }
    pub fn mark_of(&mut self, st: u8) -> Option<&mut Mark> {
        match self.rec().steps.get_mut(st as usize) { Some(Step::Mark(m)) => Some(m), _ => None }
    }
    fn slide(&mut self, st: u8, k: Key, v: f32) {
        let v = v.clamp(0.0, 1.0);
        match k {
            Key::Quality => self.rec().out.quality = (10.0 + v * 90.0).round() as u8,
            Key::VidQuality => self.set.video.3 = (v * 20.0).round() / 20.0,
            Key::MarkSize => {
                if let Some(m) = self.mark_of(st) {
                    m.size = (v * 50.0).round().max(2.0) / 50.0;
                }
            }
            Key::MarkStrength => {
                if let Some(m) = self.mark_of(st) {
                    m.strength = (v * 20.0).round().max(1.0) / 20.0;
                }
            }
            _ => {}
        }
    }
    /// What a field shows while nobody types in it.
    pub fn words(&mut self, st: u8, k: Key) -> String {
        let num = |v: u32| if v == 0 { String::new() } else { v.to_string() };
        let time = |t: f64| format!("{}:{:02}", t as u64 / 60, t as u64 % 60);
        match k {
            Key::MostKb => { let m = self.rec().out.most; num((m / 1000) as u32) }
            Key::EdgePx => match self.rec().steps.get(st as usize) { Some(Step::Resize(e)) => num(*e), _ => String::new() },
            Key::Names => self.rec().out.names.clone(),
            Key::First => self.rec().out.first.to_string(),
            Key::MarkText => self.mark_of(st).map_or(String::new(), |m| m.text.clone()),
            Key::RecipeName => self.rec().name.clone(),
            Key::SplitCount => self.set.split.0.to_string(),
            Key::SplitWide => self.set.split.1.to_string(),
            Key::VidMb => num((self.set.video.0 / 1_000_000) as u32),
            Key::PartFrom => self.set.how.part.map_or(String::new(), |p| time(p.0)),
            Key::PartTo => self.set.how.part.map_or(String::new(), |p| time(p.1)),
            Key::QrLink => self.set.qr.link.clone(),
            Key::QrWifi => self.set.qr.wifi.clone(),
            Key::QrPass => self.set.qr.pass.clone(),
            Key::QrPhone => self.set.qr.phone.clone(),
            Key::QrMessage => self.set.qr.message.clone(),
            Key::Suffix => self.set.suffix.clone(),
            Key::Find | Key::Links => self.fields.get(&(st, k)).map_or(String::new(), |f| f.text.clone()),
            _ => String::new(),
        }
    }
    /// What was typed takes effect at once, as far as it makes sense.
    fn typed(&mut self, st: u8, k: Key, s: &str) {
        let n = |lo: u32, hi: u32| s.trim().parse::<u32>().ok().map(|v| v.clamp(lo, hi));
        match k {
            Key::MostKb => self.rec().out.most = n(1, 1_000_000).map_or(0, |v| v as u64 * 1000),
            Key::EdgePx => {
                if let Some(Step::Resize(e)) = self.rec().steps.get_mut(st as usize) {
                    *e = n(1, 20_000).unwrap_or(0);
                }
            }
            Key::Names => self.rec().out.names = s.into(),
            Key::First => self.rec().out.first = n(0, 1_000_000).unwrap_or(1),
            Key::MarkText => {
                if let Some(m) = self.mark_of(st) {
                    m.text = s.into();
                }
            }
            Key::RecipeName => self.rec().name = s.into(),
            Key::SplitCount => self.set.split.0 = n(1, 100).unwrap_or(1),
            Key::SplitWide => self.set.split.1 = n(16, 20_000).unwrap_or(1080),
            Key::VidMb => self.set.video.0 = n(1, 100_000).map_or(0, |v| v as u64 * 1_000_000),
            Key::PartFrom | Key::PartTo => {
                if let (Some(t), Some(p)) = (download::clock(s), &mut self.set.how.part) {
                    *(if k == Key::PartFrom { &mut p.0 } else { &mut p.1 }) = t;
                }
            }
            Key::QrLink => self.set.qr.link = s.into(),
            Key::QrWifi => self.set.qr.wifi = s.into(),
            Key::QrPass => self.set.qr.pass = s.into(),
            Key::QrPhone => self.set.qr.phone = s.into(),
            Key::QrMessage => self.set.qr.message = s.into(),
            Key::Suffix => self.set.suffix = s.into(),
            _ => {}
        }
    }
    fn bump(&mut self, st: u8, k: Key, up: bool) {
        let big = if self.mods.shift { 10 } else { 1 };
        let v: u32 = self.words(st, k).parse().unwrap_or(0);
        let each = if k == Key::SplitWide { 10 * big } else { big };
        let v = if up { v + each } else { v.saturating_sub(each) };
        self.typed(st, k, &v.to_string());
    }

    /* ───────── typing ───────── */

    pub fn type_in(&mut self, k: (u8, Key)) {
        if self.typing == Some(k) {
            return;
        }
        self.end_typing();
        let s = self.words(k.0, k.1);
        self.fields.insert(k, Field::with(&s));
        self.typing = Some(k);
        self.wants.push(Want::Typing(true));
    }
    pub fn end_typing(&mut self) {
        if let Some(k) = self.typing.take() {
            self.wants.push(Want::Typing(false));
            if !matches!(k.1, Key::Find | Key::Links) {
                self.fields.remove(&k);
            } else if let Some(f) = self.fields.get_mut(&k) {
                f.go(f.text.len(), false);
            }
        }
    }
    pub fn text(&mut self, s: &str) {
        let Some(k) = self.typing else { return };
        if let Some(f) = self.fields.get_mut(&k) {
            f.put(s);
        }
        self.edited(k);
    }
    fn edited(&mut self, k: (u8, Key)) {
        if let Some(t) = self.fields.get(&k).map(|f| f.text.clone()) {
            self.typed(k.0, k.1, &t);
        }
        if k.1 == Key::Find {
            self.scroll[0] = 0.0;
        }
        self.poke();
    }

    /// `text` is what the key would write.
    pub fn key(&mut self, key: Press, text: Option<&str>) {
        self.poke();
        self.rest = self.now;
        let m = self.mods;
        if self.sheet.is_some() {
            match key {
                Press::Enter => {
                    let op = self.sheet.as_ref().map_or(Op::Nothing, |s| s.op);
                    self.run(op);
                }
                Press::Esc => self.run(Op::CloseSheet),
                _ => {}
            }
            return;
        }
        if m.cmd && let Press::Char(c) = key {
            let op = match c.to_ascii_lowercase() {
                'o' => Op::Add,
                'f' => Op::Find,
                'b' => Op::Side,
                '1' => Op::Home,
                '2' => Op::History,
                '3' | ',' => Op::Settings,
                'q' => Op::Quit,
                'v' => Op::Paste,
                'r' => Op::Run,
                'c' | 'x' | 'a' => {
                    if let Some(k) = self.typing && let Some(f) = self.fields.get_mut(&k) {
                        if c.eq_ignore_ascii_case(&'a') {
                            f.a = 0;
                            f.b = f.text.len();
                        } else if k.1 != Key::QrPass {
                            let s = f.text[f.range()].to_string();
                            if c.eq_ignore_ascii_case(&'x') {
                                f.put("");
                            }
                            self.wants.push(Want::CopyText(s));
                            self.edited(k);
                        }
                    }
                    return;
                }
                _ => return,
            };
            return self.run(op);
        }
        if key == Press::Enter && m.cmd {
            return self.run(Op::Run);
        }
        if let Some(k) = self.typing {
            let Some(f) = self.fields.get_mut(&k) else { return };
            let word = if cfg!(target_os = "macos") { m.alt } else { m.cmd };
            let (left, right) = if cfg!(target_os = "macos") && m.cmd { (Press::Home, Press::End) } else { (Press::Left, Press::Right) };
            match if key == Press::Left { left } else if key == Press::Right { right } else { key } {
                Press::Left => f.arrow(true, word, m.shift),
                Press::Right => f.arrow(false, word, m.shift),
                Press::Home | Press::Up => f.go(0, m.shift),
                Press::End | Press::Down => f.go(f.text.len(), m.shift),
                Press::Back => {
                    f.erase(true, word);
                    self.edited(k);
                }
                Press::Delete => {
                    f.erase(false, word);
                    self.edited(k);
                }
                Press::Enter if k.1 == Key::Links => {
                    let t = f.text.clone();
                    if self.add_links(&t) > 0 {
                        self.fields.insert(k, Field::default());
                    } else if !t.is_empty() {
                        self.tell("This does not look like a link.");
                    }
                }
                Press::Enter if k.1 == Key::Find => {
                    if let Some(t) = self.found().first().copied() {
                        self.run(Op::ClearFind);
                        self.run(Op::Open(t));
                    }
                }
                Press::Enter => self.end_typing(),
                Press::Esc if k.1 == Key::Find => self.run(Op::ClearFind),
                Press::Esc => self.end_typing(),
                Press::Tab => {
                    // to the next field on the screen
                    let all: Vec<(u8, Key)> = self.u().zones.iter().filter_map(|z| if let Act::Type(s, k) = z.act { Some((s, k)) } else { None }).collect();
                    if let Some(i) = all.iter().position(|x| *x == k) {
                        let n = all[(i + if m.shift { all.len() - 1 } else { 1 }) % all.len()];
                        self.type_in(n);
                    }
                }
                _ => {
                    if let Some(t) = text.filter(|t| !m.cmd && !t.is_empty() && !t.chars().any(char::is_control)) {
                        let t = t.to_string();
                        self.text(&t);
                    }
                }
            }
            return;
        }
        match key {
            Press::Esc if self.big.is_some() && self.shown().count() > 1 => self.run(Op::Back),
            Press::Esc if matches!(self.view, View::Tool(_)) && self.batch.is_none() => self.run(Op::Home),
            Press::Left | Press::Right if self.big.is_some() => self.run(Op::Next(key == Press::Right)),
            Press::Back | Press::Delete => {
                if let Some(id) = self.big.as_ref().map(|b| b.id) {
                    self.run(Op::Remove(id));
                }
            }
            Press::PageDown | Press::Char(' ') => self.scroll[1] += self.h * 0.7,
            Press::PageUp => self.scroll[1] -= self.h * 0.7,
            Press::Home => self.scroll[1] = 0.0,
            Press::End => self.scroll[1] = self.most[1],
            Press::Down => self.scroll[1] += 60.0,
            Press::Up => self.scroll[1] -= 60.0,
            Press::Full => self.wants.push(Want::FullScreen),
            _ => {}
        }
        self.scroll[1] = self.scroll[1].clamp(0.0, self.most[1]);
    }
    /// The tools that fit what is typed in the list.
    pub fn found(&self) -> Vec<Tool> {
        let q = self.fields.get(&(0, Key::Find)).map_or(String::new(), |f| f.text.trim().to_lowercase());
        Tool::all().filter(|t| q.is_empty() || t.name().to_lowercase().contains(&q) || t.about().1.to_lowercase().contains(&q)).collect()
    }

    /* ───────── the pointer ───────── */

    fn act_at(&mut self, x: f32, y: f32) -> Option<Act> {
        self.u().zone_at(x, y).map(|z| z.act)
    }
    pub fn point(&mut self, x: f32, y: f32) {
        let hot = self.act_at(x, y);
        let ui = self.u();
        let moved = (ui.at.0 - x).abs() + (ui.at.1 - y).abs() > 0.5;
        ui.at = (x, y);
        if ui.hot != hot {
            ui.hot = hot;
            self.poke();
        }
        if moved {
            self.rest = self.now;
        }
        self.mo.glow.to = 1.0;
        if let Some(a) = self.pressed {
            self.drag(a, x);
        }
        self.need = self.need.max(1);
    }
    pub fn leave(&mut self) {
        let ui = self.u();
        (ui.at, ui.hot) = ((-1e3, -1e3), None);
        self.mo.glow.to = 0.0;
        self.poke();
    }
    pub fn press(&mut self) {
        let (x, y) = self.u().at;
        let act = self.act_at(x, y);
        let twice = self.now - self.last_click.0 < 0.35 && (self.last_click.1 - x).abs() + (self.last_click.2 - y).abs() < 6.0;
        self.last_click = (if twice { -9.0 } else { self.now }, x, y);
        self.u().held = act;
        self.pressed = act;
        self.rest = self.now;
        if !matches!(act, Some(Act::Type(..))) {
            self.end_typing();
        }
        match act {
            Some(Act::Bar) => {
                self.pressed = None;
                self.wants.push(if twice { Want::ZoomWindow } else { Want::MoveWindow });
            }
            Some(Act::Type(s, k)) => {
                let new = self.typing != Some((s, k));
                self.type_in((s, k));
                if let Some(mut f) = self.fields.remove(&(s, k)) {
                    if twice || new && matches!(k, Key::MostKb | Key::EdgePx | Key::First | Key::SplitCount | Key::SplitWide | Key::VidMb | Key::PartFrom | Key::PartTo) {
                        // a number is mostly replaced as a whole
                        f.a = 0;
                        f.b = f.text.len();
                        self.pressed = None;
                    } else if !new {
                        let to = self.u().caret_at(&f, x);
                        f.go(to, self.mods.shift);
                    }
                    self.fields.insert((s, k), f);
                }
            }
            Some(a @ (Act::Slide(..) | Act::Compare | Act::TrimFrom | Act::TrimTo | Act::TrimAll)) => {
                self.grab = (x, y);
                self.drag(a, x);
            }
            _ => {}
        }
        self.poke();
    }
    fn drag(&mut self, a: Act, x: f32) {
        let Some(r) = self.u().zones.iter().rev().find(|z| z.act == a).map(|z| z.r) else { return };
        match a {
            Act::Slide(s, k) => self.slide(s, k, (x - r.x - 10.0) / (r.w - 20.0).max(1.0)),
            Act::Type(s, k) => {
                if let Some(mut f) = self.fields.remove(&(s, k)) {
                    let to = self.u().caret_at(&f, x);
                    f.go(to, true);
                    self.fields.insert((s, k), f);
                }
            }
            Act::Compare => {
                if let Some(b) = &mut self.big {
                    b.split = ((x - r.x) / r.w.max(1.0)).clamp(0.0, 1.0);
                }
            }
            Act::TrimFrom | Act::TrimTo | Act::TrimAll => {
                let Some(all) = self.u().zones.iter().find(|z| z.act == Act::TrimAll).map(|z| z.r) else { return };
                let Some(id) = self.big.as_ref().map(|b| b.id) else { return };
                let gif = self.tool == Tool::Gif;
                let Some(i) = self.items.iter_mut().find(|i| i.id == id) else { return };
                let Some(v) = i.clip.clone() else { return };
                let t = (((x - all.x) / all.w.max(1.0)) as f64).clamp(0.0, 1.0) * v.secs;
                let least = (v.secs * 0.02).clamp(0.1, 0.5).min(v.secs);
                let at = match a {
                    Act::TrimFrom => {
                        i.cut.0 = t.min(i.cut.1 - least).max(0.0);
                        i.cut.0
                    }
                    Act::TrimTo => {
                        i.cut.1 = t.max(i.cut.0 + least).min(v.secs);
                        i.cut.1
                    }
                    _ => t,
                };
                // a GIF has a longest length; the other end comes along
                if gif && i.cut.1 - i.cut.0 > wizlab_engine::video::LONGEST {
                    if a == Act::TrimTo { i.cut.0 = i.cut.1 - wizlab_engine::video::LONGEST } else if a == Act::TrimFrom { i.cut.1 = i.cut.0 + wizlab_engine::video::LONGEST }
                }
                self.still(id, v.clone(), at.min(v.secs - 0.05).max(0.0));
            }
            _ => {}
        }
        self.poke();
    }
    pub fn release(&mut self) {
        let held = self.pressed.take();
        self.u().held = None;
        let (x, y) = self.u().at;
        let hot = self.act_at(x, y);
        self.poke();
        if held.is_none() || held != hot {
            return;
        }
        match held.unwrap() {
            Act::Do(op) => self.run(op),
            Act::Pick(s, k, i) => self.pick(s, k, i as usize),
            Act::Flip(s, k) => self.flip(s, k),
            Act::Bump(s, k, up) => self.bump(s, k, up),
            _ => {}
        }
        self.follow();
    }
    pub fn let_go(&mut self) {
        self.pressed = None;
        self.u().held = None;
        self.poke();
    }
    pub fn wheel(&mut self, _dx: f32, dy: f32) {
        let (x, y) = self.u().at;
        if self.sheet.is_some() {
            return;
        }
        let k = self.u().zones.iter().rev().filter(|z| z.r.has(x, y)).find_map(|z| match z.act { Act::List => Some(0), Act::Panel => Some(2), Act::Page => Some(1), Act::Wall => Some(9), _ => None });
        if let Some(k @ 0..=2) = k {
            self.scroll[k] = (self.scroll[k] + dy).clamp(0.0, self.most[k]);
            self.rest = self.now;
            self.poke();
        }
    }
    pub fn cursor(&mut self) -> Cursor {
        let held = self.pressed;
        match held.or(self.u().hot) {
            Some(Act::Type(..)) => Cursor::Text,
            Some(Act::Slide(..) | Act::Compare | Act::TrimFrom | Act::TrimTo) => Cursor::Sideways,
            Some(Act::Do(_) | Act::Pick(..) | Act::Flip(..) | Act::Bump(..)) if cfg!(windows) => Cursor::Hand,
            _ => Cursor::Arrow,
        }
    }

    /* ───────── drawing ───────── */

    pub fn build(&mut self) {
        let mut ui = self.ui.take().expect("one frame at a time");
        for _ in 0..3 {
            ui.d.text.stale = false;
            self.compose(&mut ui);
            if !ui.d.text.stale {
                break; // the letter store was not wiped half-way
            }
        }
        ui.d.light = [ui.at.0, ui.at.1, self.mo.glow.v];
        // what lies under a resting pointer changes when the picture does
        if self.pressed.is_none() {
            let hot = ui.zone_at(ui.at.0, ui.at.1).map(|z| z.act);
            if hot != ui.hot {
                ui.hot = hot;
                self.need = self.need.max(1);
            }
        }
        self.ui = Some(ui);
    }
    pub fn picture(&mut self) -> gpu::Picture<'_> {
        let (w, h) = (self.w, self.h);
        let ui = self.ui.as_mut().unwrap();
        let uploads = std::mem::take(&mut ui.d.text.uploads);
        let (photos, gone) = (std::mem::take(&mut ui.d.photos), std::mem::take(&mut ui.d.gone));
        gfx::gpu::Picture { size: [w, h], dpr: ui.d.text.dpr, bg: ui.th.bg, inst: &ui.d.inst, stages: &ui.d.stages, uploads, photos, gone }
    }
    /// After the graphics chip was replaced, it has to get everything again.
    pub fn all_photos(&mut self) {
        let list: Vec<(u32, Arc<DynamicImage>)> = self.items.iter().filter_map(|i| Some((i.tex?.id, i.img.clone()?))).collect();
        for (id, i) in list {
            self.put(id, &i);
        }
        if let (Some(l), Ok(i)) = (self.logo, wizlab_engine::images::svg(include_bytes!("../assets/flask.svg"), 320)) {
            self.put(l.id, &i);
        }
        if let (Some(t), Some(i)) = (self.qr, self.qr_img.clone()) {
            self.put(t.id, &i);
        }
        // the rest is made anew
        if let Some(id) = self.big.as_ref().map(|b| b.id) {
            self.choose(id);
        }
        self.asked.0 = Recipe { name: "\0".into(), ..Default::default() };
        self.poke();
    }
}

fn collect(p: &Path, deep: u32, out: &mut Vec<PathBuf>) {
    if out.len() >= 2000 {
        return;
    }
    if p.is_dir() && deep < 4 {
        let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).map(|e| e.path()).collect();
        v.sort();
        v.iter().for_each(|p| collect(p, deep + 1, out));
    } else if p.is_file() && (files::is_image(p) || files::is_video(p)) {
        out.push(p.to_path_buf());
    }
}
fn helpers() -> (bool, bool) {
    use wizlab_engine::proc::tool;
    (tool("ffmpeg").is_some() && tool("ffprobe").is_some(), tool("yt-dlp").is_some())
}
