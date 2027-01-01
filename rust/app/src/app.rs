//! What the program knows and does. How it looks is in `views`, `tools` and `parts`; what takes time is in `work`.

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
use wizlab_engine::video::{LONGEST, Video};
use wizlab_engine::{DynamicImage, Policy, Res, download, files, privacy::Found, qr, update::Update};

/* ───────── tools ───────── */

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Tool {
    Convert, Compress, Social, Mark, Resize, Crop, Turn, Split, Private, Rename, Gif, Video, Download, Qr, Color,
}
/// The tiles of Image Tools, in their order. The QR Maker, the Media Downloader and Color Studio have a place of their own.
pub const HUB: [Tool; 12] = [Tool::Split, Tool::Gif, Tool::Convert, Tool::Compress, Tool::Resize, Tool::Crop, Tool::Turn, Tool::Social, Tool::Mark, Tool::Rename, Tool::Private, Tool::Video];

pub struct About {
    pub name: &'static str,
    /// said when the pointer rests on its tile
    pub what: &'static str,
    /// under its title
    pub sub: &'static str,
    pub icon: Icon,
    /// which of the `TILES` lies behind the icon
    pub tile: usize,
    /// on its button
    pub verb: &'static str,
}
impl Tool {
    pub fn all() -> impl Iterator<Item = Tool> {
        [Tool::Qr, Tool::Download, Tool::Color].into_iter().chain(HUB)
    }
    pub fn about(self) -> About {
        let (name, what, sub, icon, tile, verb) = match self {
            Tool::Split => ("Image Splitter", "Split a wide image into slides or equal-width slices.", "Turn a wide image into a seamless carousel.", Icon::Grid9, 3, "Export Slides"),
            Tool::Gif => ("Video to GIF", "Trim a video into a looping GIF. Preview before saving.", "Turn a moment into a loop. Trim, preview, then save.", Icon::FilmStack, 5, "Save GIF"),
            Tool::Convert => ("Image Converter", if cfg!(target_os = "macos") { "Convert SVG, RAW and photos to popular formats." } else { "Convert SVG, HEIC and photos to popular formats." }, "One place for your images. Choose a format and make it yours.", Icon::Cycle, 2, "Convert Images"),
            Tool::Compress => ("Compress Images", "Reduce image size in batches with a preview.", "Lighter images for sharing, websites and everyday work.", Icon::PhotoDown, 1, "Compress Images"),
            Tool::Resize => ("Resize Images", "Resize multiple images to a chosen longest edge.", "Resize multiple images to a chosen longest edge.", Icon::Resize, 1, "Resize Images"),
            Tool::Crop => ("Crop Images", "Crop images to a consistent aspect ratio.", "Crop images to a consistent aspect ratio.", Icon::CropTurn, 2, "Crop Images"),
            Tool::Turn => ("Rotate & Flip", "Rotate images by 90°, 180° or 270°, or mirror them.", "Rotate images by 90°, 180° or 270°, or mirror them.", Icon::Turn, 3, "Process Images"),
            Tool::Social => ("Social Sizes", "Ready sizes for Instagram, TikTok, Shopee and YouTube.", "Ready sizes for Instagram, TikTok, Shopee and YouTube.", Icon::Phone, 0, "Make Images"),
            Tool::Mark => ("Watermark", "Put your words or logo on many images.", "Put your words or logo on many images.", Icon::Drop, 4, "Add Watermark"),
            Tool::Rename => ("Rename Files", "Give many files new names at once.", "Give many files new names at once. The originals keep theirs.", Icon::Tag, 1, "Save Renamed Copies"),
            Tool::Private => ("Remove Private Data", "Take the GPS place, camera and date out of photos.", "Take the GPS place, camera and date out of photos before you share them.", Icon::Shield, 3, "Clean Images"),
            Tool::Video => ("Compress Video", "Trim a video and fit it under a size, like 16 MB for WhatsApp.", "Trim a video and fit it under a size, like 16 MB for WhatsApp.", Icon::Video, 0, "Compress Video"),
            Tool::Qr => ("QR Maker", "Make a code for a link, WiFi or WhatsApp, with your logo.", "Make a code for a link, WiFi or WhatsApp, with your logo.", Icon::Qr, 2, "Save QR Code"),
            Tool::Download => ("Media Downloader", "Videos and sound from almost any link", "A link becomes a file. Ready for your next project.", Icon::DownCircle, 3, "Download"),
            Tool::Color => ("Color Studio", "Codes, names, palettes and contrast", "Find a color, its codes and its company, and check that it can be read.", Icon::Palette, 5, "Copy"),
        };
        About { name, what, sub, icon, tile, verb }
    }
    pub fn name(self) -> &'static str {
        self.about().name
    }
    /// Tools whose work is a list of steps.
    pub fn is_recipe(self) -> bool {
        !matches!(self, Tool::Split | Tool::Private | Tool::Rename | Tool::Gif | Tool::Video | Tool::Download | Tool::Qr | Tool::Color)
    }
    pub fn takes(self, video: bool) -> bool {
        match self {
            Tool::Gif | Tool::Video => video,
            Tool::Rename => true,
            Tool::Download | Tool::Qr | Tool::Color => false,
            _ => !video,
        }
    }
    pub fn has_files(self) -> bool {
        !matches!(self, Tool::Download | Tool::Qr | Tool::Color)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum View {
    Home,
    /// every image tool, and the pictures that wait for one
    Hub,
    Tool(Tool),
    History,
    Settings,
}

/* ───────── what can be done ───────── */

/// Something that the person can change; most belong to the tool that is open.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Key {
    Find, Hist, Filter,
    Format, Quality, Most, MostKb, Names, First,
    Edge, EdgePx, Place, Fit, Ratio, At, Turns, MirrorX, MirrorY,
    MarkText, MarkSpot, MarkSize, MarkStrength, MarkDark,
    SplitBy, SplitCount, SplitWide, SplitPad, SplitJpeg,
    Preset, ShowGif, GifEdge, GifFps, GifForever, CutFrom, CutTo,
    VidMost, VidMb, VidEdge, VidQuality, VidSound,
    Links, VideoKind, SoundKind, Lines, Subs, Playlist, Part, PartFrom, PartTo,
    QrKind, QrLink, QrWifi, QrPass, QrHidden, QrPhone, QrMessage, QrInk, QrRound,
    Suffix, Updates,
    ColorTab, ColorCode, ColorInks, ColorMix, ColorGoal, ColorSide, ColorLight, ColorFind, ColorFamily, ColorFrom, ColorKind, ColorGroup,
}

/// What can be done with colors, which are written as one number.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ColorOp {
    /// uses it as the color, the text or the background
    Take(u8, u32),
    /// shows it on the first page of the tool
    Open(u32),
    Back, Copy(u32), CopyCode(u8), CopyExport,
    Check, Swap, Fix,
    Picture, Spot(u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Op {
    Nothing,
    Home, Hub, Card(u8), Open(Tool), History, Settings, Leave,
    Look(u8), FlipLook, Accent(u8), Find, ClearFind, Star(Tool), Stars, More(u8),
    Add, Paste, Run, Clear, Reveal, ShowTold, Folder, OpenFolder, Quit,
    Choose(u32), Next(bool), Remove(u32), Recent(u8), Sound(bool),
    PickLogo(u8), ClearLogo(u8), PickQrLogo, ClearQrLogo, CopyQr,
    PlayGif,
    AskClearHistory, ClearHistory, Report, ReportBatch, Show(u32), Reopen(u32), Forget(u32),
    CheckUpdate, Install,
    CloseSheet, QuitNow,
    Color(ColorOp),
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
    /// opens a list to choose from
    Menu(u8, Key),
    CloseMenu,
    /// the page, which scrolls
    Page,
    TrimFrom, TrimTo, TrimAll,
    /// the color wheel, and the picture that colors are picked from
    Wheel, Picture,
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
    /// new files are there; a phone tells its gallery
    Saved(Vec<PathBuf>),
    /// away from the program, which goes on
    #[allow(dead_code)]
    Leave,
    Paste,
    Reveal(PathBuf),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ask {
    Files,
    Folder,
    Logo(u8),
    QrLogo,
    /// for its colors
    Picture,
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
    /// its title and picture are being looked up
    pub looking: bool,
    pub long: String,
    pub img: Option<DynamicImage>,
    pub tex: Option<Tex>,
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
    pub strip: Vec<Option<Tex>>,
    pub head: f64,
    pub gif: Option<Play>,
    /// the GIF is shown instead of the video
    pub show: bool,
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
    /// the file it speaks of
    pub path: Option<PathBuf>,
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
    pub rail: Rect,
    /// the bar with the title
    pub top: Rect,
    /// the bar with the button
    pub dock: Rect,
    /// where the page may put things
    pub page: Rect,
}
pub struct Motion {
    pub dock: Spring,
    pub rail: Spring,
    pub dark: Spring,
    pub toast: Spring,
    pub sheet: Spring,
    pub page: Spring,
    pub menu: Spring,
    pub drop: Spring,
    pub glow: Spring,
}
impl Motion {
    fn all(&mut self) -> [&mut Spring; 9] {
        [&mut self.dock, &mut self.rail, &mut self.dark, &mut self.toast, &mut self.sheet, &mut self.page, &mut self.menu, &mut self.drop, &mut self.glow]
    }
}
/// A list that is open to choose from: where it belongs, and what is in it.
#[derive(Clone)]
pub struct Menu {
    pub at: Rect,
    pub names: Vec<(usize, String)>,
}

pub struct App {
    ui: Option<Box<Ui>>,
    pub set: Settings,
    pub w: f32,
    pub h: f32,
    /// the window's own buttons lie on the glass
    pub lights: bool,
    /// what the system keeps for itself at the top and the bottom of a phone's screen
    pub edge: (f32, f32),
    /// how high the keyboard of a phone stands, and for how many pictures a field is still brought above it
    keys: f32,
    lift: u8,
    finger: Option<Finger>,
    /// how fast the page goes on after a finger has left it
    fling: f32,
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

    /// how far the page is scrolled, and how far it can be
    pub scroll: f32,
    pub most: f32,
    /// the heights of the cards on this page, known once they were drawn
    pub cards: Vec<f32>,
    pub card_no: usize,
    /// a height was not as expected, so the page is drawn again at once
    pub relay: bool,
    /// lists that are shown to their end
    pub more: u8,
    pub stars_only: bool,
    /// which lines of the history are shown
    pub filter: u8,
    pub menu: Option<(u8, Key)>,
    pub menu_at: Option<Menu>,
    /// files for the first page
    pub recent: Vec<PathBuf>,
    /// the file that is shown as soon as it is open
    next: Option<u32>,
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

    pub crew: Crew,
    news: Receiver<News>,
    /// what the small pictures were last made from, and when it changed
    asked: (Recipe, Tool, u64),
    changed: f64,
    still_no: Arc<AtomicU64>,
    ids: u32,
    /// the flask with a white outline, and with a dark one
    pub logo: Option<[Tex; 2]>,
    pub qr: Option<Tex>,
    pub qr_img: Option<DynamicImage>,
    pub qr_bad: Option<String>,
    qr_asked: Option<(store::QrSet, u64)>,
    pub pad: crate::colors::Pad,
    /// whether ffmpeg and yt-dlp are here
    pub helpers: (bool, bool),
    /// yt-dlp is being brought up to date
    pub renewing: bool,
    /// the window is open, so things may be looked up by themselves
    awake: bool,
}

/// A finger on the screen, from where it came down.
struct Finger {
    from: (f32, f32),
    last: (f32, f32, f64),
    /// it moves the page, and no longer presses what lies under it
    moves: bool,
}

/// The flask for dark and for light: only its outline and cap differ.
fn flasks() -> Option<[DynamicImage; 2]> {
    let s = include_str!("../assets/flask.svg");
    let draw = |s: &str| wizlab_engine::images::svg(s.as_bytes(), 112).ok();
    Some([draw(s)?, draw(&s.replace("#ffffff", "#1c1c1e"))?])
}
/// The pointer was used for something else, so no hint comes up before it moves again.
const NEVER: f64 = f64::INFINITY;
/// Every QR colour is dark enough to be scanned.
pub const INKS: [(&str, [u8; 3]); 5] = [("Black", [17, 17, 19]), ("Blue", [26, 72, 190]), ("Green", [10, 102, 60]), ("Red", [176, 24, 30]), ("Violet", [94, 44, 176])];
pub const EDGES: [u32; 6] = [0, 3840, 2560, 1920, 1280, 800];
pub const MOSTS: [u64; 5] = [0, 200_000, 500_000, 1_000_000, 2_000_000];
pub const VID_MOSTS: [u64; 5] = [0, 8_000_000, 16_000_000, 25_000_000, 64_000_000];
pub const PRESETS: [(&str, u32, u32); 3] = [("Small", 320, 10), ("Balanced", 480, 15), ("Smooth", 720, 24)];
pub const GIF_EDGES: [u32; 5] = [320, 480, 640, 720, 960];
pub const GIF_FPS: [u32; 5] = [5, 10, 15, 20, 24];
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
            w: 1200.0, h: 780.0, lights: false, edge: (0.0, 0.0), keys: 0.0, lift: 0, finger: None, fling: 0.0, sys_dark: false, sys_solid: false, now: 0.0, need: 3,
            mo: Motion { dock: s(0.0), rail: s(0.0), dark: soft(0.0), toast: s(0.0), sheet: s(0.0), page: soft(1.0), menu: soft(0.0), drop: soft(0.0), glow: soft(0.0) },
            g: Geo::default(), mods: Mods::default(), wants: vec![],
            view: View::Home, tool: Tool::Convert, items: vec![], links: vec![], big: None, batch: None, over: None, history: store::history(), history_saved: true,
            scroll: 0.0, most: 0.0, cards: vec![], card_no: 0, relay: false, more: 0, stars_only: false, filter: 0, menu: None, menu_at: None, recent: vec![], next: None, fields: HashMap::new(), typing: None, segs: HashMap::new(), pressed: None, grab: (0.0, 0.0), last_click: (-9.0, 0.0, 0.0), rest: 0.0, tip: false, dropping: false,
            toast: None, sheet: None, update: None, installing: None,
            crew: Crew::new(line, wake), news, asked: (Recipe::default(), Tool::Qr, 0), changed: -1.0, still_no: Default::default(), ids: 1,
            logo: None, qr: None, qr_img: None, qr_bad: None, qr_asked: None, pad: Default::default(), helpers: helpers(), renewing: false, awake: false, set,
        };
        if let Some([w, d]) = flasks() {
            a.logo = Some([a.tex(&w), a.tex(&d)]);
        }
        a.apply_look(true);
        a.find_recent();
        a
    }
    /// Asks for a newer version once a day.
    pub fn greet(&mut self) {
        if self.set.updates && now() > self.set.asked + 20 * 3600 {
            self.set.asked = now();
            self.crew.check(false);
        }
        self.awake = true;
        self.keep_helper();
    }
    /// Brings yt-dlp up to date once a day, and fetches it where it is missing and wanted.
    fn keep_helper(&mut self) {
        let due = self.set.updates && now() > self.set.renewed + 20 * 3600;
        let lost = !self.helpers.1 && self.view == View::Tool(Tool::Download);
        // a phone unpacks its helpers first, and says when that is done
        let ready = !cfg!(target_os = "android") || self.helpers.1;
        if self.awake && ready && !self.renewing && (due || lost) {
            self.renewing = true;
            self.crew.renew(store::helpers());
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
    pub fn tex(&mut self, i: &DynamicImage) -> Tex {
        self.ids += 1;
        let id = self.ids;
        self.put(id, i)
    }
    pub fn put(&mut self, id: u32, i: &DynamicImage) -> Tex {
        let (w, h) = (i.width(), i.height());
        let px = i.to_rgba8().into_raw();
        self.u().d.photos.push(gpu::Photo { id, w, h, px });
        Tex { id, w, h }
    }
    pub fn free(&mut self, t: Option<Tex>) {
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
        self.glide(dt);
        self.lift_field();
        self.follow();
        self.show_one();
        self.mo.dock.to = self.has_dock() as u8 as f32;
        self.mo.rail.to = self.rail_at() as f32;
        self.mo.menu.to = self.menu.is_some() as u8 as f32;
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
        busy |= self.batch.is_some() || self.installing.is_some() || self.items.iter().any(|i| i.img.is_none() && i.bad.is_none()) || self.links.iter().any(|l| l.looking);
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
        self.changed >= 0.0 || self.toast.is_some() || self.typing.is_some() || self.big.as_ref().is_some_and(|b| b.gif.is_some()) || (!self.tip && (0.0..0.9).contains(&(self.now - self.rest)))
    }
    /// The bar with the button: where a tool does not have a button of its own, and wherever something is being worked on.
    fn has_dock(&self) -> bool {
        match self.view {
            View::Tool(Tool::Split | Tool::Color) => false,
            View::Tool(Tool::Gif | Tool::Video) => self.batch.is_some() || self.shown().next().is_some(),
            View::Tool(_) => true,
            _ => self.batch.is_some(),
        }
    }
    /// Which icon at the left belongs to this page.
    pub fn rail_at(&self) -> usize {
        match self.view {
            View::Home => 0,
            View::Tool(Tool::Qr) => 1,
            View::Hub => 2,
            View::Tool(Tool::Download) => 3,
            View::Tool(Tool::Color) => 4,
            View::Tool(_) => 2,
            View::History => 5,
            View::Settings => 6,
        }
    }
    /// One of the files is always shown large.
    fn show_one(&mut self) {
        if !matches!(self.view, View::Hub | View::Tool(_)) || matches!(self.view, View::Tool(t) if !t.has_files()) {
            return;
        }
        let ready = |i: &Item| i.img.is_some() && (!i.video || i.clip.is_some());
        if let Some(id) = self.next {
            let found = self.shown().find(|i| i.id == id).map(|i| (ready(i), i.bad.is_some()));
            if let Some((true, _) | (_, true)) = found {
                self.next = None;
            }
            if let Some((true, _)) = found {
                return self.choose(id);
            }
        }
        if self.big.is_none() {
            let first = self.shown().find(|i| ready(i)).map(|i| i.id);
            first.into_iter().for_each(|id| self.choose(id));
        }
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
                    (b.show, b.gif) = (play.is_some(), play);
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
            News::Photo(no, r) => {
                if no == self.pad.photo_no {
                    self.photo_read(r);
                }
            }
            News::Begun(id) => self.mark(id, State::Busy(-1.0)),
            News::Part(id, t) => self.mark(id, State::Busy(t)),
            News::Done(id, r) => self.made(id, r),
            News::Link(id, n) => self.hear_link(id, n),
            News::Peek(id, r) => {
                let Some(k) = self.links.iter().position(|l| l.id == id) else { return };
                self.links[k].looking = false;
                // what is wrong with a link is said when it is downloaded
                if let Ok(p) = r {
                    let tex = p.still.as_ref().map(|i| self.tex(i));
                    let l = &mut self.links[k];
                    if l.title.is_empty() {
                        l.title = p.title;
                    }
                    // the title comes first from some sites, and the rest later
                    if !p.long.is_empty() {
                        l.long = p.long;
                    }
                    if tex.is_some() {
                        (l.img, l.tex) = (p.still, tex);
                    }
                }
            }
            News::LinkDone(id, r) => {
                let r = r.map(|files| Made { after: files.iter().map(|f| files::bytes(f)).sum(), note: if files.len() == 1 { files::name(&files[0]) } else { format!("{} files", files.len()) }, files });
                self.made(id, r);
            }
            News::Update(asked, r) => match r {
                Ok(Some(u)) => {
                    let notes: String = u.notes.lines().filter(|l| !l.trim().is_empty()).take(6).map(|l| l.trim_start_matches(['#', '*', '-', ' '])).collect::<Vec<_>>().join("\n");
                    self.sheet = Some(Sheet {
                        title: format!("WizLab {} is ready", u.version),
                        text: format!("You have {}. It is a download of {}{}.{}{notes}", env!("CARGO_PKG_VERSION"), files::size(u.bytes), if cfg!(target_os = "android") { "" } else { ", and WizLab opens again by itself" }, if notes.is_empty() { "" } else { "\n\n" }),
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
                    Ok(()) if cfg!(target_os = "android") => {} // the phone asks, and closes WizLab itself
                    Ok(()) => self.close_down(),
                    Err(e) => self.tell(e),
                }
            }
            News::Renewed(r) => {
                let lost = !self.helpers.1;
                (self.renewing, self.helpers) = (false, helpers());
                if matches!(r, Ok(Some(_))) {
                    self.crew.warm();
                }
                // what did not work is tried again in an hour
                self.set.renewed = if r.is_ok() { now() } else { now() - 19 * 3600 };
                if lost && self.helpers.1 {
                    self.tell("The downloader is ready.");
                }
            }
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
        let (mut from, mut path, mut before) = (String::new(), None, 0);
        let out = r.as_ref().map(|m| m.files.clone()).unwrap_or_default();
        let state = match &r {
            Ok(m) => State::Done(m.note.clone(), m.after),
            Err(e) if e == HALTED => State::Idle,
            Err(e) => State::Failed(e.clone()),
        };
        if let Some(i) = self.items.iter_mut().find(|i| i.id == id) {
            (from, path, before) = (files::name(&i.path), Some(i.path.clone()), i.bytes);
            (i.state, i.out) = (state, out.clone());
        } else if let Some(l) = self.links.iter_mut().find(|l| l.id == id) {
            from = l.url.clone();
            (l.state, l.busy, l.out) = (state, "", out.clone());
        }
        let halted = matches!(&r, Err(e) if e == HALTED);
        if !halted {
            self.log(tool.name().into(), from, path, &r, before);
        }
        let Some(b) = &mut self.batch else { return };
        b.done += 1;
        if let Ok(m) = &r {
            self.wants.push(Want::Saved(m.files.clone()));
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
            "Stopped. What was finished is kept.".to_string()
        } else if b.bad > 0 {
            format!("Done. {good} saved, {} failed.", b.bad)
        } else {
            let less = if b.before > b.after && b.after > 0 && matches!(tool, Tool::Compress | Tool::Video) { format!(" · {} smaller", files::size(b.before - b.after)) } else { String::new() };
            format!("Done. {good} saved{less}.")
        };
        if b.last.is_some() && !matches!(self.view, View::Tool(t) if t == b.tool) {
            self.tell_op(format!("{} · {text}", b.tool.name()), "Show", b.last.clone());
        }
        self.over = Some((b.tool, text, b.last));
    }
    fn log(&mut self, tool: String, from: String, path: Option<PathBuf>, r: &Res<Made>, before: u64) {
        let e = match r {
            Ok(m) => Entry { when: now(), tool, from, path, to: m.files.first().cloned(), note: m.note.clone(), before, after: m.after },
            Err(e) => Entry { when: now(), tool, from, path, to: None, note: e.clone(), before, after: 0 },
        };
        self.history.insert(0, e);
        self.history.truncate(500);
        self.history_saved = false;
    }
    fn keep_history(&mut self) {
        if !self.history_saved {
            store::save_history(&self.history);
            self.history_saved = true;
            self.find_recent();
        }
    }
    /// The newest files that are still there, each once.
    fn find_recent(&mut self) {
        self.recent.clear();
        for e in &self.history {
            let there = |p: &&PathBuf| p.is_file() && (files::is_image(p) || files::is_video(p));
            if let Some(p) = e.to.as_ref().filter(there).or(e.path.as_ref().filter(there)) && !self.recent.contains(p) {
                self.recent.push(p.clone());
                if self.recent.len() == 5 {
                    break;
                }
            }
        }
    }

    pub fn tell(&mut self, s: impl Into<String>) {
        self.toast = Some(Toast { text: s.into(), op: None, path: None, till: self.now + 4.5 });
        self.mo.toast.to = 1.0;
        self.poke();
    }
    fn tell_op(&mut self, s: String, label: &'static str, p: Option<PathBuf>) {
        self.tell(s);
        if let (Some(t), Some(p)) = (&mut self.toast, p) {
            (t.op, t.path) = (Some((label, Op::ShowTold)), Some(p));
        }
    }

    /* ───────── files ───────── */

    pub fn shown(&self) -> impl Iterator<Item = &Item> {
        let (t, all) = (self.tool, !matches!(self.view, View::Tool(_)));
        self.items.iter().filter(move |i| all || t.takes(i.video))
    }
    /// Takes in files, and everything in folders.
    pub fn add(&mut self, list: Vec<PathBuf>) {
        let mut all = vec![];
        for p in list {
            collect(&p, 0, &mut all);
        }
        let (n, had) = (all.len(), self.items.len());
        // elsewhere the files say where to go: pictures to the image tools, a video to Video to GIF
        if !matches!(self.view, View::Tool(t) if t.has_files()) && n > 0 {
            let video = all.iter().all(|p| files::is_video(p));
            self.run(if video { Op::Open(Tool::Gif) } else { Op::Hub });
        }
        let hub = self.view == View::Hub;
        let first = all.first().cloned();
        let mut other = 0;
        for p in all {
            let video = files::is_video(&p);
            if self.items.iter().any(|i| i.path == p) {
                continue;
            }
            other += !(hub || self.tool.takes(video)) as usize;
            self.ids += 1;
            let id = self.ids;
            self.crew.open(id, p.clone(), video);
            self.items.push(Item { id, bytes: files::bytes(&p), path: p, video, w: 0, h: 0, img: None, tex: None, seen: None, bad: None, found: None, clip: None, cut: (0.0, 0.0), state: State::Idle, out: vec![] });
        }
        let new = self.items.len() - had;
        self.over = None;
        self.next = self.items.iter().find(|i| Some(&i.path) == first.as_ref()).map(|i| i.id);
        if n == 0 {
            self.tell("There are no pictures or videos in that.");
        } else if new == 0 && n > 1 {
            self.tell("These files are here already.");
        } else if other == new {
            self.tell(if self.tool.takes(true) { "This tool works with videos. The photos are kept for the other tools." } else { "This tool works with photos. The videos are kept for the other tools." });
        }
        self.poke();
    }
    pub fn dropped(&mut self, list: Vec<PathBuf>) {
        self.dropping = false;
        if self.view == View::Tool(Tool::Qr) {
            if let Some(p) = list.into_iter().find(|p| files::is_image(p)) {
                self.set.qr.logo = Some(p);
            }
        } else if self.view == View::Tool(Tool::Color) && self.sheet.is_none() {
            match list.into_iter().find(|p| files::is_image(p)) {
                Some(p) => self.open_photo(p),
                None => self.tell("Colors can only be picked from a picture."),
            }
        } else if self.sheet.is_none() {
            self.add(list);
        }
        self.poke();
    }
    pub fn add_links(&mut self, s: &str) -> usize {
        let new: Vec<String> = download::links(s).into_iter().filter(|u| !self.links.iter().any(|l| l.url == *u && !matches!(l.state, State::Done(..)))).collect();
        let mut ask = vec![];
        for url in &new {
            self.ids += 1;
            ask.push((self.ids, url.clone()));
            self.links.push(Link { id: self.ids, url: url.clone(), title: String::new(), place: None, busy: "", note: String::new(), state: State::Idle, out: vec![], looking: self.awake, long: String::new(), img: None, tex: None });
        }
        if self.awake {
            self.crew.peek(ask);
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
                Ok(p) if self.view == View::Tool(Tool::Color) => self.open_photo(p),
                Ok(p) => self.add(vec![p]),
                Err(e) => self.tell(e),
            }
        } else if let (View::Tool(Tool::Color), Some(c)) = (self.view, text.as_deref().and_then(wizlab_engine::color::read)) {
            self.take_color(0, c);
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
        if let Some(k) = self.links.iter().position(|l| l.id == id) {
            let l = self.links.remove(k);
            self.free(l.tex);
        }
        if self.big.as_ref().is_some_and(|b| b.id == id) {
            self.unchoose();
        }
    }
    pub fn choose(&mut self, id: u32) {
        self.unchoose();
        let Some(i) = self.items.iter().find(|i| i.id == id) else { return };
        let mut b = Big { id, ..Default::default() };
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
        }
        self.view = v;
        (self.scroll, self.more, self.menu) = (0.0, 0, None);
        self.segs.clear();
        self.cards.clear();
        self.mo.page.set(0.0);
        self.mo.page.to = 1.0;
        if v == View::Home {
            self.find_recent();
        }
        self.keep_helper();
        self.follow();
        self.show_one();
    }
    /// What was chosen in the tool that is open.
    pub fn rec(&mut self) -> &mut Recipe {
        self.set.tools.entry(self.tool).or_insert_with(|| first(self.tool))
    }

    pub fn run(&mut self, op: Op) {
        self.poke();
        if self.sheet.is_some() && !matches!(op, Op::CloseSheet | Op::Install | Op::QuitNow | Op::ClearHistory | Op::Quit) {
            return;
        }
        match op {
            Op::Nothing => {}
            Op::Home => self.go(View::Home),
            Op::Open(t) => self.go(View::Tool(t)),
            Op::History => self.go(View::History),
            Op::Settings => self.go(View::Settings),
            Op::Hub => self.go(View::Hub),
            // the same pages as in the bar at the left, but each button has its own feel
            Op::Card(i) => self.go([View::Tool(Tool::Qr), View::Hub, View::Tool(Tool::Download), View::Tool(Tool::Color)][i as usize % 4]),
            // a tool lies behind the page it was opened from
            Op::Leave => self.go(if self.rail_at() == 2 && self.view != View::Hub { View::Hub } else { View::Home }),
            Op::Look(i) => {
                self.set.look = [Look::Light, Look::Dark, Look::System][i as usize % 3];
                self.apply_look(false);
            }
            Op::Accent(i) => self.set.accent = i,
            Op::FlipLook => {
                self.set.look = if self.mo.dark.to > 0.5 { Look::Light } else { Look::Dark };
                self.apply_look(false);
            }
            Op::Find => {
                if self.view != View::History {
                    self.go(View::Hub);
                }
                self.scroll = 0.0;
                self.type_in((0, if self.view == View::History { Key::Hist } else { Key::Find }));
            }
            Op::ClearFind => {
                self.end_typing();
                self.fields.remove(&(0, if self.view == View::History { Key::Hist } else { Key::Find }));
            }
            Op::Stars => self.stars_only = !self.stars_only,
            Op::More(i) => self.more ^= 1 << i,
            Op::Star(t) => {
                if self.set.stars.contains(&t) { self.set.stars.retain(|s| *s != t) } else { self.set.stars.push(t) }
            }
            Op::Color(c) => self.color_run(c),
            Op::Add => self.wants.push(Want::Files(if self.view == View::Tool(Tool::Color) { Ask::Picture } else { Ask::Files })),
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
            Op::ShowTold => {
                if let Some(p) = self.toast.as_ref().and_then(|t| t.path.clone()) {
                    self.wants.push(Want::Reveal(p));
                }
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
            Op::Recent(i) => {
                if let Some(p) = self.recent.get(i as usize).cloned() {
                    self.add(vec![p]);
                }
            }
            Op::Sound(on) => self.set.how.kind = if on { self.set.kinds.1 } else { self.set.kinds.0 },
            Op::Next(fwd) => {
                let ids: Vec<u32> = self.shown().filter(|i| i.img.is_some()).map(|i| i.id).collect();
                if let Some(k) = self.big.as_ref().and_then(|b| ids.iter().position(|i| *i == b.id)) {
                    let n = ids.len();
                    self.choose(ids[(k + if fwd { 1 } else { n - 1 }) % n]);
                }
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
            Op::PlayGif => {
                let Some(b) = &mut self.big else { return };
                if b.gif.is_some() || b.making {
                    b.show = b.gif.is_some();
                    return;
                }
                let id = b.id;
                let Some((v, (from, to))) = self.items.iter().find(|i| i.id == id).and_then(|i| Some((i.clip.clone()?, i.cut))) else { return };
                let to = to.min(from + LONGEST);
                let no = self.still_no.fetch_add(1, Relaxed) + 1;
                self.crew.gif(no, v, work::gif_plan(&self.set, from, to));
                self.big.as_mut().unwrap().making = true;
            }
            Op::AskClearHistory => self.sheet = Some(Sheet { title: "Clear the history?".into(), text: "Only the list goes away. The files that were made stay where they are.".into(), yes: "Clear", no: "Keep", op: Op::ClearHistory, danger: true }),
            Op::ClearHistory => {
                self.sheet = None;
                self.history.clear();
                store::save_history(&self.history);
                self.find_recent();
            }
            Op::Report => {
                let rows = self.history.iter().map(|e| [e.tool.clone(), e.path.as_ref().map_or(e.from.clone(), |p| p.display().to_string()), e.to.as_ref().map_or(String::new(), |p| p.display().to_string()), e.note.clone(), e.before.to_string(), e.after.to_string()]).collect();
                self.report("WizLab history", rows);
            }
            Op::ReportBatch => {
                let tool = self.tool.name();
                let rows = self.shown().filter_map(|i| {
                    let (note, after) = match &i.state { State::Done(n, a) => (n.clone(), *a), State::Failed(e) => (format!("Error: {e}"), 0), _ => return None };
                    Some([tool.to_string(), i.path.display().to_string(), i.out.first().map_or(String::new(), |p| p.display().to_string()), note, i.bytes.to_string(), after.to_string()])
                }).collect();
                self.report(&format!("{tool} report"), rows);
            }
            Op::Forget(i) => {
                if (i as usize) < self.history.len() {
                    self.history.remove(i as usize);
                    store::save_history(&self.history);
                }
            }
            Op::Reopen(i) => {
                let Some(e) = self.history.get(i as usize).cloned() else { return };
                let Some(t) = Tool::all().find(|t| e.tool.starts_with(t.name())) else { return };
                if t == Tool::Download {
                    self.go(View::Tool(t));
                    self.add_links(&e.from);
                } else if let Some(p) = e.path.filter(|p| p.is_file()) {
                    self.go(View::Tool(t));
                    self.add(vec![p]);
                } else {
                    self.tell("This file was moved or deleted.");
                }
            }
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
        if tool == Tool::Color {
            return;
        }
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
                    Ok(m) => self.over = Some((tool, format!("Saved as {}.", files::name(&m.files[0])), m.files.first().cloned())),
                    Err(e) => self.tell(e.clone()),
                }
                self.log(tool.name().into(), "QR code".into(), None, &r, 0);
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
                        cut.1 = cut.1.min(cut.0 + LONGEST);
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

    /// A table for a spreadsheet.
    fn report(&mut self, name: &str, rows: Vec<[String; 6]>) {
        let q = |s: &str| {
            // a spreadsheet must not take a file's name for a formula
            let s = if s.starts_with(['=', '+', '-', '@']) { format!("'{s}") } else { s.to_string() };
            format!("\"{}\"", s.replace('"', "\"\""))
        };
        let mut s = String::from("\u{feff}Tool,Original,Result,Details,Size before,Size after\r\n");
        for r in &rows {
            s += &(r[..4].iter().map(|v| q(v)).chain(r[4..].iter().cloned()).collect::<Vec<_>>().join(",") + "\r\n");
        }
        match (Policy { folder: self.set.folder.clone(), suffix: String::new() }).save(s.as_bytes(), name, "csv") {
            Ok(p) => self.tell_op(format!("{} was saved.", files::name(&p)), "Show", Some(p)),
            Err(e) => self.tell(e),
        }
    }

    pub fn picked(&mut self, ask: Ask, list: Vec<PathBuf>) {
        let Some(p) = list.first().cloned() else { return };
        match ask {
            Ask::Files => self.add(list),
            Ask::Folder => self.set.folder = p,
            Ask::Logo(k) => {
                if let Some(Step::Mark(m)) = self.rec().steps.get_mut(k as usize) {
                    m.logo = Some(p);
                }
            }
            Ask::QrLogo => self.set.qr.logo = Some(p),
            Ask::Picture => self.open_photo(p),
        }
        self.poke();
    }
    /* ───────── choices ───────── */

    pub fn pick_of(&mut self, st: u8, k: Key) -> usize {
        let at = |list: &[u32], v: u32| list.iter().position(|x| *x == v).unwrap_or(99);
        let s = &self.set;
        match k {
            Key::SplitBy => s.split.2 as usize,
            Key::SplitPad => !s.split.3 as usize,
            Key::SplitJpeg => s.split.4 as usize,
            Key::Filter => self.filter as usize,
            Key::ShowGif => self.big.as_ref().is_some_and(|b| b.show || b.making) as usize,
            Key::Preset => PRESETS.iter().position(|p| (p.1, p.2) == (s.gif.0, s.gif.1)).unwrap_or(99),
            Key::GifEdge => at(&GIF_EDGES, s.gif.0),
            Key::GifFps => at(&GIF_FPS, s.gif.1),
            Key::VidMost => VID_MOSTS.iter().position(|v| *v == s.video.0).unwrap_or(99),
            Key::VidEdge => at(&VID_EDGES, s.video.1),
            Key::VideoKind => download::Kind::ALL.iter().position(|v| *v == s.kinds.0).unwrap_or(0),
            Key::SoundKind => download::Kind::ALL.iter().position(|v| *v == s.kinds.1).unwrap_or(3),
            Key::Lines => at(&LINES, s.how.lines),
            Key::Subs => SUBS.iter().position(|v| *v == s.how.subs).unwrap_or(0),
            Key::ColorTab => s.color.tab as usize,
            Key::ColorInks => s.color.inks as usize,
            Key::ColorGoal => s.color.goal as usize,
            Key::ColorSide => s.color.side as usize,
            Key::ColorFamily => s.color.family as usize,
            Key::ColorFrom => s.color.from as usize,
            Key::ColorKind => s.color.kind as usize,
            Key::QrKind => s.qr.kind as usize,
            Key::QrInk => s.qr.ink as usize,
            Key::QrRound => s.qr.round as usize,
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
            Key::Filter => self.filter = i as u8,
            Key::ShowGif if i == 1 => self.run(Op::PlayGif),
            Key::ShowGif => {
                if let Some(b) = &mut self.big {
                    b.show = false;
                }
            }
            Key::Preset => (s.gif.0, s.gif.1) = (PRESETS[i].1, PRESETS[i].2),
            Key::GifEdge => s.gif.0 = GIF_EDGES[i],
            Key::GifFps => s.gif.1 = GIF_FPS[i],
            Key::VidMost => s.video.0 = VID_MOSTS[i],
            Key::VidEdge => s.video.1 = VID_EDGES[i],
            Key::VideoKind => (s.kinds.0, s.how.kind) = (download::Kind::ALL[i], download::Kind::ALL[i]),
            Key::SoundKind => (s.kinds.1, s.how.kind) = (download::Kind::ALL[i], download::Kind::ALL[i]),
            Key::Lines => s.how.lines = LINES[i],
            Key::Subs => s.how.subs = SUBS[i].into(),
            Key::ColorTab => self.pick_tab(i as u8),
            Key::ColorInks => s.color.inks = i == 1,
            Key::ColorGoal => s.color.goal = i as u8,
            Key::ColorSide => s.color.side = i as u8,
            Key::ColorFamily => (s.color.family, self.scroll) = (i as u8, 0.0),
            Key::ColorFrom => s.color.from = i as u8,
            Key::ColorKind => s.color.kind = i as u8,
            Key::QrKind => s.qr.kind = i as u8,
            Key::QrInk => s.qr.ink = i as u8,
            Key::QrRound => s.qr.round = i == 1,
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
        if matches!(k, Key::Preset | Key::GifEdge | Key::GifFps) && let Some(b) = &mut self.big {
            let g = b.gif.take().map(|g| g.tex);
            self.free(g);
        }
    }
    pub fn flag(&mut self, st: u8, k: Key) -> bool {
        match k {
            Key::GifForever => self.set.gif.2,
            Key::VidSound => self.set.video.2,
            Key::Playlist => self.set.how.playlist,
            Key::Part => self.set.how.part.is_some(),
            Key::QrHidden => self.set.qr.hidden,
            Key::ColorGroup => self.set.color.skip & self.export_bit(st) == 0,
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
            Key::GifForever => self.set.gif.2 = !self.set.gif.2,
            Key::VidSound => self.set.video.2 = !self.set.video.2,
            Key::Playlist => self.set.how.playlist = !self.set.how.playlist,
            Key::Part => self.set.how.part = if self.set.how.part.is_some() { None } else { Some((0.0, 30.0)) },
            Key::QrHidden => self.set.qr.hidden = !self.set.qr.hidden,
            Key::ColorGroup => self.set.color.skip ^= self.export_bit(st),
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
            (Key::ColorMix | Key::ColorLight, _) => self.color_level(st, k),
            (Key::CutFrom | Key::CutTo, _) => self.cut_now().map_or(0.0, |(a, b, all)| (if k == Key::CutFrom { a } else { b } / all) as f32),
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
            Key::ColorMix | Key::ColorLight => self.slide_color(st, k, v),
            Key::VidQuality => self.set.video.3 = (v * 20.0).round() / 20.0,
            Key::CutFrom | Key::CutTo => {
                if let Some((_, _, all)) = self.cut_now() {
                    self.set_cut(k == Key::CutFrom, v as f64 * all);
                }
            }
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
    /// Where the chosen video begins and ends, and how long it is.
    pub fn cut_now(&self) -> Option<(f64, f64, f64)> {
        let id = self.big.as_ref()?.id;
        let i = self.items.iter().find(|i| i.id == id)?;
        let (from, to) = i.cut;
        Some((from, if self.tool == Tool::Gif { to.min(from + LONGEST) } else { to }, i.clip.as_ref()?.secs))
    }
    /// Moves the beginning or the end of the chosen video.
    fn set_cut(&mut self, begin: bool, t: f64) {
        let Some(id) = self.big.as_ref().map(|b| b.id) else { return };
        let gif = self.tool == Tool::Gif;
        let Some(i) = self.items.iter_mut().find(|i| i.id == id) else { return };
        let Some(v) = i.clip.clone() else { return };
        let least = (v.secs * 0.02).clamp(0.1, 0.5).min(v.secs);
        // a GIF has a longest length; the other end comes along
        let at = if begin {
            i.cut.0 = t.min(i.cut.1 - least).max(0.0);
            if gif {
                i.cut.1 = i.cut.1.min(i.cut.0 + LONGEST);
            }
            i.cut.0
        } else {
            i.cut.1 = t.max(i.cut.0 + least).min(v.secs);
            if gif {
                i.cut.0 = i.cut.0.max(i.cut.1 - LONGEST);
            }
            i.cut.1
        };
        self.still(id, v.clone(), at.min(v.secs - 0.05).max(0.0));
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
            Key::SplitCount => self.set.split.0.to_string(),
            Key::SplitWide => self.set.split.1.to_string(),
            Key::VidMb => num((self.set.video.0 / 1_000_000) as u32),
            Key::CutFrom => self.cut_now().map_or(String::new(), |c| format!("{:.1}", c.0)),
            Key::CutTo => self.cut_now().map_or(String::new(), |c| format!("{:.1}", c.1)),
            Key::PartFrom => self.set.how.part.map_or(String::new(), |p| time(p.0)),
            Key::PartTo => self.set.how.part.map_or(String::new(), |p| time(p.1)),
            Key::QrLink => self.set.qr.link.clone(),
            Key::QrWifi => self.set.qr.wifi.clone(),
            Key::QrPass => self.set.qr.pass.clone(),
            Key::QrPhone => self.set.qr.phone.clone(),
            Key::QrMessage => self.set.qr.message.clone(),
            Key::Suffix => self.set.suffix.clone(),
            Key::ColorCode => self.color_at(st).to_string(),
            Key::Find | Key::Hist | Key::Links | Key::ColorFind => self.fields.get(&(st, k)).map_or(String::new(), |f| f.text.clone()),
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
            Key::SplitCount => self.set.split.0 = n(1, 100).unwrap_or(1),
            Key::SplitWide => self.set.split.1 = n(16, 20_000).unwrap_or(1080),
            Key::VidMb => self.set.video.0 = n(1, 100_000).map_or(0, |v| v as u64 * 1_000_000),
            Key::PartFrom | Key::PartTo => {
                if let (Some(t), Some(p)) = (download::clock(s), &mut self.set.how.part) {
                    *(if k == Key::PartFrom { &mut p.0 } else { &mut p.1 }) = t;
                }
            }
            Key::CutFrom | Key::CutTo => {
                if let Some(t) = download::clock(s) {
                    self.set_cut(k == Key::CutFrom, t);
                }
            }
            Key::ColorCode => {
                if let Some(c) = wizlab_engine::color::read(s) {
                    self.set_color(st, c);
                }
            }
            Key::ColorFind => self.scroll = 0.0,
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
        if k == (0, Key::ColorCode) {
            self.keep_color();
        }
        let s = self.words(k.0, k.1);
        self.fields.insert(k, Field::with(&s));
        self.typing = Some(k);
        self.lift = 3;
        self.wants.push(Want::Typing(true));
    }
    pub fn end_typing(&mut self) {
        if let Some(k) = self.typing.take() {
            self.wants.push(Want::Typing(false));
            if !matches!(k.1, Key::Find | Key::Hist | Key::Links | Key::ColorFind) {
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
        self.poke();
    }

    /// `text` is what the key would write.
    pub fn key(&mut self, key: Press, text: Option<&str>) {
        self.poke();
        self.rest = NEVER;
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
        if let Some((st, k)) = self.menu {
            // up and down choose another, as in every list of this kind
            let names: Vec<usize> = self.menu_at.iter().flat_map(|m| m.names.iter().map(|n| n.0)).collect();
            let on = self.pick_of(st, k);
            let i = names.iter().position(|n| *n == on);
            match key {
                Press::Down if !names.is_empty() => self.pick(st, k, names[i.map_or(0, |i| (i + 1).min(names.len() - 1))]),
                Press::Up if !names.is_empty() => self.pick(st, k, names[i.map_or(0, |i| i.saturating_sub(1))]),
                _ => self.menu = None,
            }
            return self.follow();
        }
        if m.cmd && let Press::Char(c) = key {
            let op = match c.to_ascii_lowercase() {
                'o' => Op::Add,
                'f' => Op::Find,
                '1' => Op::Home,
                '2' => Op::Open(Tool::Qr),
                '3' => Op::Hub,
                '4' => Op::Open(Tool::Download),
                '5' => Op::Open(Tool::Color),
                '6' => Op::History,
                '7' | ',' => Op::Settings,
                'z' if self.view == View::Tool(Tool::Color) => Op::Color(ColorOp::Back),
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
                Press::Enter if k.1 == Key::ColorCode => {
                    let t = f.text.clone();
                    match self.guess(&t) {
                        Some(c) => self.set_color(k.0, c),
                        None if t.trim().is_empty() => {}
                        None => self.tell("Enter a color like #70E6D2, rgb(112, 230, 210), hsl(170, 70%, 67%) or a name like Coral."),
                    }
                    self.end_typing();
                }
                Press::Esc if k.1 == Key::ColorFind => {
                    self.fields.remove(&k);
                    self.end_typing();
                }
                Press::Enter => self.end_typing(),
                Press::Esc if matches!(k.1, Key::Find | Key::Hist) => self.run(Op::ClearFind),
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
            Press::Esc if self.view != View::Home => self.run(Op::Leave),
            Press::Left | Press::Right if self.big.is_some() => self.run(Op::Next(key == Press::Right)),
            Press::Back | Press::Delete => {
                if let Some(id) = self.big.as_ref().map(|b| b.id) {
                    self.run(Op::Remove(id));
                }
            }
            Press::PageDown | Press::Char(' ') => self.scroll += self.h * 0.7,
            Press::PageUp => self.scroll -= self.h * 0.7,
            Press::Home => self.scroll = 0.0,
            Press::End => self.scroll = self.most,
            Press::Down => self.scroll += 60.0,
            Press::Up => self.scroll -= 60.0,
            Press::Full => self.wants.push(Want::FullScreen),
            _ => {}
        }
        self.scroll = self.scroll.clamp(0.0, self.most);
    }
    /// The tiles that fit what is searched for.
    pub fn found(&self) -> Vec<Tool> {
        let q = self.fields.get(&(0, Key::Find)).map_or(String::new(), |f| f.text.trim().to_lowercase());
        HUB.into_iter().filter(|t| (!self.stars_only || self.set.stars.contains(t)) && (q.is_empty() || t.name().to_lowercase().contains(&q) || t.about().what.to_lowercase().contains(&q))).collect()
    }

    /* ───────── the pointer ───────── */

    /// Where something to press is, by its name, after bringing it into view: for checks that use the program as a person does.
    #[cfg(any(test, feature = "drive"))]
    pub fn reach(&mut self, name: &str) -> Option<Rect> {
        self.build();
        let find = |a: &mut App, n: &str| a.u().zones.iter().rev().find(|z| format!("{:?}", z.act) == n).map(|z| z.r);
        // a choice may still be in a list that is closed
        if find(self, name).is_none() && name.starts_with("Pick(") {
            let n = format!("Menu({})", name[5..].rsplit_once(',')?.0);
            let act = self.u().zones.iter().find(|z| format!("{:?}", z.act) == n).map(|z| z.act)?;
            self.reach(&n)?;
            self.act(act);
            self.build();
        }
        let r = find(self, name)?;
        if self.menu.is_none() && !(70.0..self.h - 90.0).contains(&(r.y + r.h / 2.0)) && self.most > 0.0 && r.x > 86.0 {
            self.scroll = (self.scroll + r.y + r.h / 2.0 - self.h / 2.0).clamp(0.0, self.most);
            self.build();
        }
        find(self, name)
    }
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
        if self.pressed.is_none() {
            self.look_closer(hot, x, y);
        }
        if let Some(a) = self.pressed {
            self.drag(a, x);
        }
        self.need = self.need.max(1);
    }
    pub fn leave(&mut self) {
        let ui = self.u();
        (ui.at, ui.hot) = ((-1e3, -1e3), None);
        self.mo.glow.to = 0.0;
        self.aim(None, false);
        self.poke();
    }
    /// The lens follows the pointer over the picture that colors are picked from.
    fn look_closer(&mut self, hot: Option<Act>, x: f32, y: f32) {
        let at = self.u().zones.iter().find(|z| hot == Some(Act::Picture) && z.act == Act::Picture).map(|z| (z.r, x, y));
        self.aim(at, false);
    }
    pub fn press(&mut self) {
        let (x, y) = self.u().at;
        let act = self.act_at(x, y);
        let twice = self.now - self.last_click.0 < 0.35 && (self.last_click.1 - x).abs() + (self.last_click.2 - y).abs() < 6.0;
        self.last_click = (if twice { -9.0 } else { self.now }, x, y);
        self.u().held = act;
        self.pressed = act;
        self.rest = NEVER;
        // a color that is offered while its name is typed is still there when the button is let go
        if !matches!(act, Some(Act::Type(..) | Act::Do(Op::Color(ColorOp::Take(..))))) {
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
                    if twice || new && matches!(k, Key::MostKb | Key::EdgePx | Key::First | Key::SplitCount | Key::SplitWide | Key::VidMb | Key::PartFrom | Key::PartTo | Key::CutFrom | Key::CutTo) {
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
            Some(a @ (Act::Slide(..) | Act::TrimFrom | Act::TrimTo | Act::TrimAll | Act::Wheel | Act::Picture)) => {
                if matches!(a, Act::Wheel | Act::Picture | Act::Slide(_, Key::ColorMix)) {
                    self.keep_color();
                }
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
            Act::Slide(s, Key::ColorLight) => self.slide(s, Key::ColorLight, (x - r.x - 14.0) / (r.w - 28.0).max(1.0)),
            Act::Slide(s, k) => self.slide(s, k, (x - r.x - 10.0) / (r.w - 20.0).max(1.0)),
            Act::Wheel => { let y = self.u().at.1; self.turn_wheel(r, x, y) }
            Act::Picture => { let y = self.u().at.1; self.aim(Some((r, x, y)), true) }
            Act::Type(s, k) => {
                if let Some(mut f) = self.fields.remove(&(s, k)) {
                    let to = self.u().caret_at(&f, x);
                    f.go(to, true);
                    self.fields.insert((s, k), f);
                }
            }
            Act::TrimFrom | Act::TrimTo | Act::TrimAll => {
                let Some(all) = self.u().zones.iter().find(|z| z.act == Act::TrimAll).map(|z| z.r) else { return };
                let Some((_, _, secs)) = self.cut_now() else { return };
                let t = (((x - all.x) / all.w.max(1.0)) as f64).clamp(0.0, 1.0) * secs;
                if a == Act::TrimAll {
                    let b = self.big.as_ref().map(|b| b.id);
                    if let Some(i) = self.items.iter().find(|i| Some(i.id) == b) && let Some(v) = i.clip.clone() {
                        self.still(i.id, v, t.min(secs - 0.05).max(0.0));
                    }
                } else {
                    self.set_cut(a == Act::TrimFrom, t);
                }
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
        self.act(held.unwrap());
    }
    fn act(&mut self, a: Act) {
        match a {
            Act::Do(op) => self.run(op),
            Act::Menu(s, k) => self.menu = if self.menu == Some((s, k)) { None } else { Some((s, k)) },
            Act::CloseMenu => self.menu = None,
            Act::Pick(s, k, i) => {
                self.menu = None;
                self.pick(s, k, i as usize);
            }
            Act::Flip(s, k) => self.flip(s, k),
            Act::Bump(s, k, up) => self.bump(s, k, up),
            _ => {}
        }
        self.follow();
    }
    /// A screen so narrow that everything stands under each other, and the icons are at the bottom.
    pub fn phone(&self) -> bool {
        self.w < 700.0
    }
    /// How much the system keeps for itself at the top and at the bottom, and how high its keyboard stands.
    #[allow(dead_code)]
    pub fn edges(&mut self, top: f32, low: f32, keys: f32) {
        // the icons go under the keyboard, and the button that does the work stands on it
        self.edge = (top, if keys > 0.0 { (keys - 68.0).max(low) } else { low });
        if keys > 0.0 {
            self.lift = 3;
        } else if std::mem::replace(&mut self.keys, keys) > 0.0 {
            self.end_typing(); // the person put the keyboard away
        }
        self.keys = keys;
        self.poke();
    }
    /// What is being typed into is brought above the keyboard.
    fn lift_field(&mut self) {
        let Some(k) = self.typing.filter(|_| self.lift > 0) else { return };
        self.lift -= 1;
        let low = self.h - self.edge.1 - if self.mo.dock.to > 0.5 { 150.0 } else { 80.0 };
        let top = self.edge.0 + 70.0;
        if let Some(r) = self.u().zones.iter().find(|z| z.act == Act::Type(k.0, k.1)).map(|z| z.r) {
            let by = (r.y + r.h - low).max(0.0).min(r.y - top);
            self.scroll = (self.scroll + by).clamp(0.0, self.most);
        }
        self.poke();
    }
    /// The button that every Android phone has: out of what is open, then a step back, and at the end away.
    pub fn back(&mut self) {
        if self.sheet.is_some() || self.menu.is_some() || self.typing.is_some() {
            self.key(Press::Esc, None);
        } else if self.view == View::Home {
            self.wants.push(Want::Leave);
        } else {
            self.run(Op::Leave);
        }
    }
    /// Python, ffmpeg and yt-dlp have been unpacked.
    #[allow(dead_code)]
    pub fn tools_ready(&mut self) {
        self.helpers = helpers();
        self.crew.warm();
        self.keep_helper();
    }
    /// Writes down what has to last.
    pub fn keep(&mut self) {
        self.set.save();
        store::save_history(&self.history);
    }
    /// A finger is wider than a pointer: what is small is also found right beside it, within 44 points.
    fn near(&mut self, x: f32, y: f32) -> (f32, f32) {
        let dull = |a: Act| matches!(a, Act::Page | Act::Bar | Act::Wall | Act::CloseMenu);
        if self.act_at(x, y).is_some_and(|a| !dull(a)) {
            return (x, y);
        }
        let z = &self.u().zones;
        // what lies over the page hides what is under it
        let from = z.iter().rposition(|z| z.r.has(x, y) && dull(z.act)).unwrap_or(0);
        let far = |r: Rect| { let (mx, my) = ((44.0 - r.w).max(0.0) / 2.0, (44.0 - r.h).max(0.0) / 2.0); rect(r.x - mx, r.y - my, r.w + 2.0 * mx, r.h + 2.0 * my) };
        z[from..].iter().filter(|z| !dull(z.act) && far(z.r).has(x, y)).map(|z| (x.clamp(z.r.x + 1.0, z.r.x + z.r.w - 1.0), y.clamp(z.r.y + 1.0, z.r.y + z.r.h - 1.0))).min_by(|a, b| {
            let d = |p: &(f32, f32)| (p.0 - x).powi(2) + (p.1 - y).powi(2);
            d(a).total_cmp(&d(b))
        }).unwrap_or((x, y))
    }
    pub fn touch_down(&mut self, x: f32, y: f32) {
        self.fling = 0.0;
        let (x, y) = self.near(x, y);
        self.point(x, y);
        self.finger = Some(Finger { from: (x, y), last: (x, y, self.now), moves: false });
        // these are moved in every direction, so the page stays
        if matches!(self.act_at(x, y), Some(Act::Wheel | Act::Picture | Act::TrimFrom | Act::TrimTo)) {
            self.press();
        }
    }
    pub fn touch_move(&mut self, x: f32, y: f32) {
        let Some(mut f) = self.finger.take() else { return };
        if self.pressed.is_some() {
            self.point(x, y);
        } else {
            let (dx, dy) = (x - f.from.0, y - f.from.1);
            if !f.moves && dx.abs().max(dy.abs()) > 9.0 {
                if dx.abs() > dy.abs() && matches!(self.act_at(f.from.0, f.from.1), Some(Act::Slide(..) | Act::TrimAll)) {
                    self.point(f.from.0, f.from.1);
                    self.press();
                    self.point(x, y);
                } else {
                    f.moves = true;
                }
            }
            if f.moves {
                let dy = f.last.1 - y;
                self.wheel(0.0, dy);
                if dy != 0.0 {
                    let v = dy / ((self.now - f.last.2) as f32).max(0.004);
                    self.fling = self.fling * 0.4 + v * 0.6;
                }
            }
        }
        if (x, y) != (f.last.0, f.last.1) {
            f.last = (x, y, self.now);
        }
        self.finger = Some(f);
    }
    pub fn touch_up(&mut self, x: f32, y: f32) {
        // a slow phone leaves out the last part of the way
        self.touch_move(x, y);
        let Some(f) = self.finger.take() else { return };
        if self.pressed.is_some() {
            self.point(x, y);
            self.release();
        } else if !f.moves {
            self.point(f.from.0, f.from.1);
            self.press();
            self.release();
        }
        if !f.moves || self.now - f.last.2 > 0.08 || self.fling.abs() < 60.0 {
            self.fling = 0.0;
        }
        self.leave(); // nothing rests on a screen of glass
    }
    /// The system took the finger for itself.
    pub fn touch_lost(&mut self) {
        (self.finger, self.fling) = (None, 0.0);
        self.let_go();
        self.leave();
    }
    fn glide(&mut self, dt: f32) {
        if self.fling != 0.0 && self.finger.is_none() {
            let to = (self.scroll + self.fling * dt).clamp(0.0, self.most);
            self.fling = if to == self.scroll || self.fling.abs() < 20.0 { 0.0 } else { self.fling * (-3.0 * dt).exp() };
            self.scroll = to;
            self.poke();
        }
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
        // the first thing under the pointer that scrolls, or that nothing scrolls under
        let on = self.u().zones.iter().rev().filter(|z| z.r.has(x, y)).find_map(|z| match z.act { Act::Page => Some(true), Act::Wall | Act::CloseMenu => Some(false), _ => None });
        if on == Some(true) {
            self.scroll = (self.scroll + dy).clamp(0.0, self.most);
            self.pad.hide_lens();
            self.rest = NEVER;
            self.poke();
        }
    }
    pub fn cursor(&mut self) -> Cursor {
        let held = self.pressed;
        match held.or(self.u().hot) {
            Some(Act::Type(..)) => Cursor::Text,
            Some(Act::Slide(..) | Act::TrimFrom | Act::TrimTo) => Cursor::Sideways,
            Some(Act::Do(_) | Act::Pick(..) | Act::Flip(..) | Act::Bump(..) | Act::Menu(..)) if cfg!(windows) => Cursor::Hand,
            _ => Cursor::Arrow,
        }
    }

    /* ───────── drawing ───────── */

    pub fn build(&mut self) {
        if self.view == View::Tool(Tool::Color) {
            self.need_wheels();
        }
        let mut ui = self.ui.take().expect("one frame at a time");
        for _ in 0..4 {
            (ui.d.text.stale, self.relay) = (false, false);
            self.compose(&mut ui);
            if !ui.d.text.stale && !self.relay {
                break; // the letter store was not wiped half-way, and every card was as high as expected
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
        let list: Vec<(u32, DynamicImage)> = self.links.iter().filter_map(|l| Some((l.tex?.id, l.img.clone()?))).collect();
        for (id, i) in list {
            self.put(id, &i);
        }
        if let (Some(l), Some(i)) = (self.logo, flasks()) {
            l.iter().zip(&i).for_each(|(l, i)| { self.put(l.id, i); });
        }
        if let (Some(t), Some(i)) = (self.qr, self.qr_img.clone()) {
            self.put(t.id, &i);
        }
        self.color_photos();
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
