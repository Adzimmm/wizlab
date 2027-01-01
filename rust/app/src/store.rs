//! What is remembered between two times the program is open: choices, recipes and history. All of it stays on this computer.

use crate::app::Tool;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
use std::path::PathBuf;
use wizlab_engine::download::{How, Kind};
use wizlab_engine::images::Format;
use wizlab_engine::recipe::*;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Look {
    System,
    Light,
    Dark,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub size: Option<[f64; 2]>,
    pub look: Look,
    /// which of the accent colours
    pub accent: u8,
    pub folder: PathBuf,
    pub suffix: String,
    pub stars: Vec<Tool>,
    /// what was chosen in every tool; each is a recipe with one step
    pub tools: BTreeMap<Tool, Recipe>,
    pub recipes: Vec<Recipe>,
    pub recipe: usize,
    /// a recipe starts as soon as pictures are dropped on it
    pub at_once: bool,
    pub watch: Option<PathBuf>,
    pub watching: bool,
    /// the recipe that the folder is for
    pub watch_with: usize,
    pub split: (u32, u32, bool, bool, bool),
    pub gif: (u32, u32, bool),
    pub video: (u64, u32, bool, f32),
    pub how: How,
    /// the kind of file chosen for videos, and the one for sound
    pub kinds: (Kind, Kind),
    pub updates: bool,
    pub asked: u64,
    pub qr: QrSet,
}
impl Default for Settings {
    fn default() -> Settings {
        let home = dirs::home_dir().unwrap_or_default();
        Settings {
            size: None,
            look: Look::System,
            accent: 0,
            folder: dirs::download_dir().unwrap_or_else(|| home.join("Downloads")),
            suffix: "_WizLab".into(),
            stars: vec![],
            tools: BTreeMap::new(),
            recipes: starters(),
            recipe: 0,
            at_once: true,
            watch: None,
            watching: false,
            watch_with: 0,
            // how many, how wide, by width, fill up, as JPEG
            split: (5, 1080, false, true, false),
            gif: (480, 15, true),
            video: (16_000_000, 1280, true, 0.6),
            how: How::default(),
            kinds: (Kind::Mp4, Kind::Mp3),
            updates: true,
            asked: 0,
            qr: QrSet::default(),
        }
    }
}

/// What was typed for a QR code. The WiFi password is left out: it is not written to the disk.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct QrSet {
    pub kind: u8,
    pub link: String,
    pub wifi: String,
    #[serde(skip)]
    pub pass: String,
    pub hidden: bool,
    pub phone: String,
    pub message: String,
    pub ink: u8,
    pub round: bool,
    pub logo: Option<PathBuf>,
}
impl Default for QrSet {
    fn default() -> QrSet {
        QrSet { kind: 0, link: String::new(), wifi: String::new(), pass: String::new(), hidden: false, phone: String::new(), message: String::new(), ink: 0, round: true, logo: None }
    }
}

/// What a tool does before anybody changes it.
pub fn first(t: Tool) -> Recipe {
    let r = |steps, format, quality| Recipe { name: String::new(), steps, out: Out { format, quality, ..Default::default() } };
    match t {
        Tool::Convert => r(vec![Step::Resize(0)], Some(Format::Png), 90),
        Tool::Compress => r(vec![Step::Resize(0)], Some(Format::Auto), 75),
        Tool::Social => r(vec![Step::Social { to: 0, fit: Fit::Fill }], Some(Format::Jpeg), 90),
        Tool::Mark => r(vec![Step::Mark(Mark::default())], None, 92),
        Tool::Resize => r(vec![Step::Resize(1920)], None, 90),
        Tool::Crop => r(vec![Step::Crop { ratio: 0, at: 0.5 }], None, 92),
        Tool::Turn => r(vec![Step::Turn { turns: 1, x: false, y: false }], None, 95),
        Tool::Rename => Recipe { out: Out { names: "{name}-{nn}".into(), ..Default::default() }, ..Default::default() },
        _ => Recipe::default(),
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    /// seconds since 1970
    pub when: u64,
    pub tool: String,
    pub from: String,
    /// where the original is
    #[serde(default)]
    pub path: Option<PathBuf>,
    pub to: Option<PathBuf>,
    pub note: String,
    pub before: u64,
    pub after: u64,
}

fn dir() -> PathBuf {
    if cfg!(test) {
        return std::env::temp_dir().join(format!("wizlab test {}", std::process::id())); // never the person's own settings
    }
    std::env::var_os("WIZLAB_HOME").map(PathBuf::from).unwrap_or_else(|| dirs::data_dir().unwrap_or_default().join("WizLab Rust"))
}
fn load<T: DeserializeOwned>(name: &str) -> Option<T> {
    let p = dir().join(name);
    let d = std::fs::read(&p).ok()?;
    let r = serde_json::from_slice(&d);
    if r.is_err() {
        // something is wrong with it; it is kept, because it may hold recipes
        let _ = std::fs::rename(&p, p.with_extension("damaged.json"));
    }
    r.ok()
}
fn save<T: Serialize>(name: &str, v: &T) {
    let go = || -> std::io::Result<()> {
        std::fs::create_dir_all(dir())?;
        let mut t = tempfile::NamedTempFile::new_in(dir())?;
        serde_json::to_writer_pretty(&mut t, v)?;
        t.persist(dir().join(name))?;
        Ok(())
    };
    if let Err(e) = go() {
        eprintln!("{name} could not be saved: {e}");
    }
}
impl Settings {
    pub fn load() -> Settings {
        load("settings.json").unwrap_or_default()
    }
    pub fn save(&self) {
        save("settings.json", self);
    }
}
pub fn history() -> Vec<Entry> {
    load("history.json").unwrap_or_default()
}
pub fn save_history(h: &[Entry]) {
    save("history.json", &h);
}
pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
/// Keeps what went wrong, because a window has no other place to say it.
pub fn note_crash(s: &str) {
    let _ = std::fs::create_dir_all(dir());
    let _ = std::fs::write(dir().join("crash.txt"), format!("WizLab {} at {}\n{s}\n", env!("CARGO_PKG_VERSION"), now()));
}
