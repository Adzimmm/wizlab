//! Everything that takes time, away from the window: pictures are opened, shown before they are made, and made.

use crate::app::Tool;
use crate::store::Settings;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex};
use wizlab_engine::images::{Format, Slices, decode, encode, shrink, slice};
use wizlab_engine::privacy::{self, Found};
use wizlab_engine::proc::Halt;
use wizlab_engine::recipe::{Recipe, rename};
use wizlab_engine::video::{self, GifPlan, Shrink, Video};
use wizlab_engine::{DynamicImage, Policy, Res, download, files, qr, update};

/// The longest edge of the pictures in the grid.
pub const THUMB: u32 = 360;
/// … and of one that fills the window.
pub const LARGE: u32 = 1800;

pub type Wake = Arc<dyn Fn() + Send + Sync>;

pub struct Opened {
    pub img: Arc<DynamicImage>,
    pub w: u32,
    pub h: u32,
    pub found: Option<Found>,
    pub clip: Option<Video>,
}
pub struct Made {
    pub files: Vec<PathBuf>,
    pub after: u64,
    pub note: String,
}

/// What the workers have to say.
pub enum News {
    Opened(u32, Res<Opened>),
    /// a small picture as it will be
    Seen(u32, u64, Res<DynamicImage>),
    /// the chosen one as it was, and as it will be, with its true size
    Large(u32, DynamicImage),
    Real(u32, u64, Res<(DynamicImage, u32, u32, u64)>),
    Strip(u32, usize, DynamicImage),
    Still(u32, DynamicImage),
    Gif(u64, Res<(Vec<DynamicImage>, u64, f64)>),
    Qr(u64, Res<DynamicImage>),
    Begun(u32),
    Part(u32, f32),
    Done(u32, Res<Made>),
    Link(u32, download::News),
    LinkDone(u32, Res<Vec<PathBuf>>),
    Arrived(Vec<PathBuf>),
    Watched(PathBuf, Res<Made>),
    /// whether the person asked for it, and what was found
    Update(bool, Res<Option<update::Update>>),
    Installed(Res<()>),
    Said(String),
}

type Job = Box<dyn FnOnce() + Send>;
type Queue = Arc<(Mutex<VecDeque<Job>>, Condvar)>;

/// A few threads that take one thing after the other.
#[derive(Clone)]
pub struct Crew {
    jobs: Queue,
    pub line: Sender<News>,
    pub wake: Wake,
    /// what was asked last; older previews are not worth finishing
    pub gen_now: Arc<AtomicU64>,
}
impl Crew {
    pub fn new(line: Sender<News>, wake: Wake) -> Crew {
        let jobs: Queue = Default::default();
        for i in 0..hands() {
            let jobs = jobs.clone();
            let _ = std::thread::Builder::new().name(format!("worker {i}")).spawn(move || {
                loop {
                    let job = {
                        let mut q = jobs.0.lock().unwrap_or_else(|e| e.into_inner());
                        loop {
                            match q.pop_front() {
                                Some(j) => break j,
                                None => q = jobs.1.wait(q).unwrap_or_else(|e| e.into_inner()),
                            }
                        }
                    };
                    let _ = catch_unwind(AssertUnwindSafe(job));
                }
            });
        }
        Crew { jobs, line, wake, gen_now: Default::default() }
    }
    fn add(&self, first: bool, job: impl FnOnce(&Crew) + Send + 'static) {
        let me = self.clone();
        let job: Job = Box::new(move || job(&me));
        let mut q = self.jobs.0.lock().unwrap_or_else(|e| e.into_inner());
        if first { q.push_front(job) } else { q.push_back(job) }
        self.jobs.1.notify_one();
    }
    pub fn say(&self, n: News) {
        let _ = self.line.send(n);
        (self.wake)();
    }
    fn stale(&self, no: u64) -> bool {
        self.gen_now.load(Relaxed) != no
    }

    pub fn open(&self, id: u32, p: PathBuf, video: bool) {
        self.add(false, move |c| {
            let r = guard(|| {
                if video {
                    let halt = Halt::default();
                    let v = video::inspect(&p, &halt)?;
                    let img = video::still(&v, (v.secs * 0.1).min(1.0), THUMB, &halt)?;
                    return Ok(Opened { img: Arc::new(img.into()), w: v.w, h: v.h, found: None, clip: Some(v) });
                }
                let full = decode(&p)?;
                let (w, h) = (full.width(), full.height());
                Ok(Opened { img: Arc::new(small(full, THUMB)), w, h, found: privacy::look(&p).ok(), clip: None })
            });
            c.say(News::Opened(id, r));
        });
    }
    pub fn see(&self, id: u32, no: u64, img: Arc<DynamicImage>, k: f32, r: Recipe) {
        self.add(false, move |c| {
            if !c.stale(no) {
                c.say(News::Seen(id, no, guard(|| r.apply((*img).clone(), k))));
            }
        });
    }
    pub fn large(&self, id: u32, p: PathBuf) {
        self.add(true, move |c| {
            if let Ok(i) = guard(|| decode(&p)) {
                c.say(News::Large(id, small(i, LARGE)));
            }
        });
    }
    pub fn real(&self, id: u32, no: u64, p: PathBuf, r: Recipe) {
        self.add(true, move |c| {
            if c.stale(no) {
                return;
            }
            let v = guard(|| {
                let m = r.run(&p, 0)?;
                let t = tempfile::Builder::new().suffix(&format!(".{}", m.ext)).tempfile().map_err(|e| e.to_string())?;
                std::fs::write(t.path(), &m.data).map_err(|e| e.to_string())?;
                // what is shown is the finished file itself, with every flaw that it has
                let i = if m.ext == "heic" || m.ext == "jp2" || m.ext == "icns" { r.apply(decode(&p)?, 1.0)? } else { decode(t.path())? };
                Ok((small(i, LARGE), m.w, m.h, m.data.len() as u64))
            });
            c.say(News::Real(id, no, v));
        });
    }
    pub fn strip(&self, id: u32, v: Video, n: usize) {
        self.add(true, move |c| {
            for i in 0..n {
                if let Ok(s) = video::still(&v, v.secs * (i as f64 + 0.5) / n as f64, 160, &Halt::default()) {
                    c.say(News::Strip(id, i, s.into()));
                }
            }
        });
    }
    /// One picture out of a video; only the newest wish is granted.
    pub fn still(&self, id: u32, v: Video, at: f64, no: u64, newest: Arc<AtomicU64>) {
        self.add(true, move |c| {
            if newest.load(Relaxed) == no && let Ok(s) = video::still(&v, at, 1280, &Halt::default()) {
                c.say(News::Still(id, s.into()));
            }
        });
    }
    pub fn gif(&self, no: u64, v: Video, mut g: GifPlan) {
        self.add(true, move |c| {
            let all = g.to - g.from;
            g.to = g.to.min(g.from + 6.0);
            let r = guard(|| {
                use image::AnimationDecoder;
                let d = video::gif(&v, &g, &Halt::default())?;
                let size = (d.len() as f64 * all / (g.to - g.from)) as u64;
                let f = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(d)).and_then(|d| d.into_frames().collect_frames()).map_err(|e| e.to_string())?;
                Ok((f.into_iter().map(|f| f.into_buffer().into()).collect(), size, 1.0 / g.fps as f64))
            });
            c.say(News::Gif(no, r));
        });
    }
    pub fn qr(&self, no: u64, q: qr::Qr) {
        self.add(true, move |c| c.say(News::Qr(no, guard(|| qr::draw(&q, 1200)))));
    }

    /// Makes files out of everything in `list`, a few at a time.
    pub fn batch(&self, tool: Tool, list: Vec<(u32, PathBuf, Option<Video>, (f64, f64))>, set: Settings, r: Recipe, halt: Halt) {
        let list = Arc::new(list);
        let next = Arc::new(AtomicUsize::new(0));
        // ffmpeg uses every core by itself
        let n = if matches!(tool, Tool::Gif | Tool::Video) { 1 } else { hands().min(list.len()).max(1) };
        for _ in 0..n {
            let (c, list, next, set, r, halt) = (self.clone(), list.clone(), next.clone(), set.clone(), r.clone(), halt.clone());
            std::thread::spawn(move || {
                loop {
                    let i = next.fetch_add(1, Relaxed);
                    let Some((id, p, v, cut)) = list.get(i) else { return };
                    let made = if halt.load(Relaxed) {
                        Err(wizlab_engine::proc::HALTED.to_string())
                    } else {
                        c.say(News::Begun(*id));
                        guard(|| make(tool, p, v.as_ref(), *cut, i, &set, &r, &halt, |t| c.say(News::Part(*id, t))))
                    };
                    c.say(News::Done(*id, made));
                }
            });
        }
    }
    pub fn fetch(&self, list: Vec<(u32, String)>, how: download::How, save: Policy, halt: Halt) {
        let list = Arc::new(Mutex::new(VecDeque::from(list)));
        for _ in 0..3 {
            let (c, list, how, save, halt) = (self.clone(), list.clone(), how.clone(), save.clone(), halt.clone());
            std::thread::spawn(move || {
                loop {
                    let Some((id, url)) = list.lock().ok().and_then(|mut l| l.pop_front()) else { return };
                    let r = if halt.load(Relaxed) {
                        Err(wizlab_engine::proc::HALTED.to_string())
                    } else {
                        c.say(News::Begun(id));
                        guard(|| download::fetch(&url, &how, &save, &halt, |n| c.say(News::Link(id, n))))
                    };
                    c.say(News::LinkDone(id, r));
                }
            });
        }
    }
    /// Looks at a folder until `halt` is set.
    pub fn watch(&self, folder: PathBuf, halt: Halt) {
        let c = self.clone();
        std::thread::spawn(move || {
            let mut w = wizlab_engine::watch::Watch::new(&folder);
            while !halt.load(Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                let new = w.look();
                if !new.is_empty() && !halt.load(Relaxed) {
                    c.say(News::Arrived(new));
                }
            }
        });
    }
    pub fn arrived(&self, files: Vec<PathBuf>, first: usize, r: Recipe, save: Policy) {
        for (n, p) in files.into_iter().enumerate() {
            let (r, save) = (r.clone(), save.clone());
            self.add(false, move |c| {
                let m = guard(|| recipe(&p, first + n, &r, &save));
                c.say(News::Watched(p, m));
            });
        }
    }
    pub fn check(&self, asked: bool) {
        let c = self.clone();
        std::thread::spawn(move || c.say(News::Update(asked, update::check(env!("CARGO_PKG_VERSION"), &Halt::default()))));
    }
    pub fn install(&self, u: update::Update, halt: Halt) {
        let c = self.clone();
        std::thread::spawn(move || {
            let go = || {
                let d = tempfile::tempdir().map_err(|e| e.to_string())?;
                let f = update::fetch(&u, d.path(), &halt)?;
                update::install(&f, &halt)
            };
            c.say(News::Installed(go()));
        });
    }
    /// The downloader brings itself up to date; sites change all the time.
    pub fn renew(&self) {
        let c = self.clone();
        std::thread::spawn(move || {
            let go = || -> Res<String> {
                let o = wizlab_engine::proc::run(std::process::Command::new(wizlab_engine::proc::need("yt-dlp")?).arg("-U"), &Halt::default()).map_err(|e| e.last())?;
                Ok(String::from_utf8_lossy(&o).lines().last().unwrap_or("The downloader is up to date.").to_string())
            };
            c.say(News::Said(go().unwrap_or_else(|e| if cfg!(target_os = "macos") { "Update it in Terminal with: brew upgrade yt-dlp".into() } else { e })));
        });
    }
}

fn hands() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 4)
}
/// A picture that makes its reader stumble must not take the program along.
fn guard<T>(f: impl FnOnce() -> Res<T>) -> Res<T> {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| Err("This file could not be used. It may be damaged.".into()))
}
fn small(i: DynamicImage, edge: u32) -> DynamicImage {
    let i = shrink(i, edge);
    if i.color().has_alpha() { i.into_rgba8().into() } else { i.into_rgb8().into() }
}

pub fn save_to(set: &Settings, renamed: bool) -> Policy {
    Policy { folder: set.folder.clone(), suffix: if renamed { String::new() } else { set.suffix.clone() } }
}
fn recipe(p: &Path, n: usize, r: &Recipe, save: &Policy) -> Res<Made> {
    let m = r.run(p, n)?;
    let f = save.save(&m.data, &m.stem, m.ext)?;
    Ok(Made { files: vec![f], after: m.data.len() as u64, note: format!("{} × {}", m.w, m.h) })
}

#[allow(clippy::too_many_arguments)]
fn make(tool: Tool, p: &Path, v: Option<&Video>, (from, to): (f64, f64), n: usize, set: &Settings, r: &Recipe, halt: &Halt, tell: impl FnMut(f32)) -> Res<Made> {
    let save = save_to(set, !r.out.names.trim().is_empty());
    match tool {
        Tool::Rename => {
            let (w, h) = v.map_or((0, 0), |v| (v.w, v.h));
            let sized = r.out.names.contains("{w}") || r.out.names.contains("{h}");
            let (w, h) = if w == 0 && sized { decode(p).map(|i| (i.width(), i.height()))? } else { (w, h) };
            let f = save.copy(p, &rename(&r.out.names, p, n as u32 + r.out.first, w, h), &p.extension().unwrap_or_default().to_string_lossy())?;
            Ok(Made { after: files::bytes(&f), note: files::name(&f), files: vec![f] })
        }
        Tool::Private => {
            let (d, ext, found) = privacy::clean(p)?;
            let f = save.save(&d, &files::stem(p), &ext)?;
            Ok(Made { files: vec![f], after: d.len() as u64, note: if found.any() { format!("Removed: {}", found.words()) } else { "Nothing private was inside".into() } })
        }
        Tool::Split => {
            let parts = slice(&decode(p)?, &slices(set));
            let name = files::safe(&files::stem(p));
            // a folder of its own, and never one that is there already
            let base = set.folder.join(format!("{name} slices"));
            let dir = (1..).map(|i| if i == 1 { base.clone() } else { set.folder.join(format!("{name} slices {i}")) }).find(|d| !d.exists()).unwrap_or(base);
            let save = Policy { folder: dir, suffix: String::new() };
            let (mut out, mut after) = (vec![], 0);
            for (i, s) in parts.iter().enumerate() {
                if halt.load(Relaxed) {
                    return Err(wizlab_engine::proc::HALTED.into());
                }
                let (d, ext) = encode(s, if set.split.4 { Format::Jpeg } else { Format::Png }, 95)?;
                after += d.len() as u64;
                out.push(save.save(&d, &format!("{name}-{:02}", i + 1), ext)?);
            }
            Ok(Made { note: format!("{} slices", out.len()), files: out, after })
        }
        Tool::Gif => {
            let v = v.ok_or("This video could not be read.")?;
            let d = video::gif(v, &gif_plan(set, from, to), halt)?;
            let f = save.save(&d, &files::stem(p), "gif")?;
            Ok(Made { files: vec![f], after: d.len() as u64, note: format!("{:.1} s", to - from) })
        }
        Tool::Video => {
            let v = v.ok_or("This video could not be read.")?;
            let t = save.stage()?;
            let (most, edge, sound, quality) = set.video;
            video::shrink(v, &Shrink { from, to, edge, most, quality, sound }, t.path(), halt, tell)?;
            let f = save.publish(t, &files::stem(p), "mp4")?;
            Ok(Made { after: files::bytes(&f), files: vec![f], note: format!("{:.0} s", to - from) })
        }
        _ => recipe(p, n, r, &save),
    }
}
pub fn slices(set: &Settings) -> Slices {
    let (count, wide, by_width, pad, _) = set.split;
    Slices { count, wide: by_width.then_some(wide), pad }
}
pub fn gif_plan(set: &Settings, from: f64, to: f64) -> GifPlan {
    let (edge, fps, forever) = set.gif;
    GifPlan { from, to, edge, fps, forever }
}
