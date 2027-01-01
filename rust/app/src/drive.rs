//! Runs the program without a window from a small script, for checking how it looks and behaves.
//!
//! `wizlab --drive script.txt`, one command on every line:
//! `size w h [scale]`, `look dark|light`, `open Tool`, `run Op`, `add file…`, `drop file…`, `links text`,
//! `press name of a zone`, `click x y`, `move x y`, `drag x y x y`, `wheel y`, `key [cmd+]name`, `type text`,
//! `wait seconds`, `idle`, `shot file`, `say what`, `expect what value`

use crate::app::*;
use crate::gfx::gpu::Gpu;
use crate::store::{Look, Settings};
use std::path::PathBuf;
use std::sync::Arc;

struct Run {
    app: App,
    gpu: Gpu,
    now: f64,
    slow: f64,
}
impl Run {
    fn frame(&mut self) {
        self.now += 1.0 / 60.0;
        self.app.now = self.now;
        if self.app.step(1.0 / 60.0) {
            let t = std::time::Instant::now();
            self.app.build();
            self.slow = self.slow.max(t.elapsed().as_secs_f64());
            let pic = self.app.picture();
            if !pic.uploads.is_empty() || !pic.photos.is_empty() || !pic.gone.is_empty() {
                let _ = self.gpu.read(&pic);
            }
        }
        for w in std::mem::take(&mut self.app.wants) {
            match w {
                Want::CopyImage(w, h, _) => println!("  wants CopyImage {w}×{h}"),
                w => println!("  wants {w:?}"),
            }
        }
    }
    /// Goes on with the true speed of time, because others are working.
    fn wait(&mut self, secs: f64) {
        for _ in 0..(secs * 60.0) as usize {
            self.frame();
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
    }
    fn idle(&mut self) {
        for _ in 0..60 * 60 {
            self.wait(0.1);
            let a = &self.app;
            let big = a.big.as_ref().is_some_and(|b| b.making || b.before.is_none());
            if a.batch.is_none() && a.installing.is_none() && !big && a.items.iter().all(|i| i.img.is_some() || i.bad.is_some()) {
                break;
            }
        }
        self.wait(0.8);
    }
    fn click(&mut self, x: f32, y: f32) {
        self.app.point(x, y);
        self.app.press();
        self.frame();
        self.frame();
        self.app.release();
        self.frame();
    }
}

pub fn run(path: &str) {
    let script = std::fs::read_to_string(path).expect("a script");
    let mut set = Settings::load();
    set.updates = false;
    let mut first = (1280.0, 800.0, 1.0);
    if let Some(l) = script.lines().find(|l| l.starts_with("size ")) {
        let v: Vec<f32> = l.split_whitespace().skip(1).filter_map(|v| v.parse().ok()).collect();
        first = (v[0], v[1], v.get(2).copied().unwrap_or(1.0));
    }
    let (w, h, dpr) = first;
    let gpu = pollster::block_on(Gpu::new(None, (w * dpr) as u32, (h * dpr) as u32)).expect("a graphics chip");
    let mut app = App::new(set, dpr, true, Arc::new(|| {}));
    app.lights = true;
    app.resize(w, h);
    let mut r = Run { app, gpu, now: 0.0, slow: 0.0 };
    r.wait(0.1);
    let mut bad = 0;
    for l in script.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (cmd, rest) = l.split_once(' ').unwrap_or((l, ""));
        let n: Vec<f32> = rest.split_whitespace().filter_map(|v| v.parse().ok()).collect();
        let files = || rest.split(" | ").map(PathBuf::from).collect::<Vec<_>>();
        match cmd {
            "size" => {
                let d = n.get(2).copied().unwrap_or(1.0);
                r.app.u().d.text.set_dpr(d);
                r.gpu.resize((n[0] * d) as u32, (n[1] * d) as u32);
                r.app.resize(n[0], n[1]);
            }
            "look" => {
                r.app.set.look = if rest == "dark" { Look::Dark } else { Look::Light };
                r.app.apply_look(true);
            }
            "open" => match Tool::all().find(|t| format!("{t:?}") == rest) {
                Some(t) => r.app.run(Op::Open(t)),
                None => panic!("no tool {rest}"),
            },
            "run" => {
                let id = |v: &App| v.items.first().map(|i| i.id).or(v.links.first().map(|l| l.id)).unwrap_or(0);
                let op = match rest {
                    "Home" => Op::Home, "History" => Op::History, "Settings" => Op::Settings, "Hub" => Op::Hub, "Leave" => Op::Leave, "Run" => Op::Run, "Clear" => Op::Clear, "Stars" => Op::Stars, "ReportBatch" => Op::ReportBatch,
                    "Choose" => Op::Choose(id(&r.app)), "PlayGif" => Op::PlayGif, "CopyQr" => Op::CopyQr,
                    "Report" => Op::Report, "Quit" => Op::Quit, "CloseSheet" => Op::CloseSheet, "CheckUpdate" => Op::CheckUpdate,
                    s => s.strip_prefix("Accent ").map(|n| Op::Accent(n.parse().unwrap())).unwrap_or_else(|| panic!("no command {s}")),
                };
                r.app.run(op);
            }
            "add" => r.app.add(files()),
            "drop" => r.app.dropped(files()),
            "hover" => r.app.dropping = rest == "on",
            "logo" => r.app.picked(if r.app.view == View::Tool(Tool::Qr) { Ask::QrLogo } else { Ask::Logo(0) }, files()),
            "picture" => r.app.picked(Ask::Picture, files()),
            "folder" => r.app.picked(Ask::Folder, files()),
            "links" => println!("  {} links", r.app.add_links(rest)),
            "paste" => r.app.pasted(Some(rest.into()), None),
            "press" => {
                let z = r.app.reach(rest);
                match z {
                    Some(z) => r.click(z.x + z.w / 2.0, z.y + z.h / 2.0),
                    None => {
                        println!("  NOT THERE: {rest}");
                        bad += 1;
                    }
                }
            }
            "click" => r.click(n[0], n[1]),
            "move" => r.app.point(n[0], n[1]),
            "drag" => {
                r.app.point(n[0], n[1]);
                r.app.press();
                for i in 1..=12 {
                    let t = i as f32 / 12.0;
                    r.app.point(n[0] + (n[2] - n[0]) * t, n[1] + (n[3] - n[1]) * t);
                    r.frame();
                }
                r.app.release();
            }
            "edge" => r.app.edge = (n[0], n[1]),
            "swipe" => {
                r.app.touch_down(n[0], n[1]);
                for i in 1..=8 {
                    let t = i as f32 / 8.0;
                    r.frame();
                    r.app.touch_move(n[0] + (n[2] - n[0]) * t, n[1] + (n[3] - n[1]) * t);
                }
                r.app.touch_up(n[2], n[3]);
            }
            "tap" => {
                r.app.touch_down(n[0], n[1]);
                r.frame();
                r.app.touch_up(n[0], n[1]);
            }
            "wheel" => r.app.wheel(0.0, n[0]),
            "key" => {
                let (m, k) = rest.rsplit_once('+').unwrap_or(("", rest));
                r.app.mods = Mods { cmd: m.contains("cmd"), shift: m.contains("shift"), alt: m.contains("alt") };
                let c = k.chars().next().unwrap();
                let key = match k { "enter" => Press::Enter, "esc" => Press::Esc, "tab" => Press::Tab, "back" => Press::Back, "up" => Press::Up, "down" => Press::Down, "left" => Press::Left, "right" => Press::Right, "home" => Press::Home, "end" => Press::End, "space" => Press::Char(' '), _ => Press::Char(c) };
                r.app.key(key, (k.len() == 1).then_some(k));
                r.app.mods = Mods::default();
            }
            "type" => rest.chars().for_each(|c| r.app.key(Press::Char(c), Some(&c.to_string()))),
            "wait" => r.wait(n[0] as f64),
            "idle" => r.idle(),
            "greet" => r.app.greet(),
            "shot" => {
                r.app.build();
                let (w, h, px) = r.gpu.read(&r.app.picture());
                wizlab_engine::RgbaImage::from_raw(w, h, px).unwrap().save(rest).expect("a place for the picture");
                println!("  {rest} {w}×{h}");
            }
            "say" | "expect" => {
                let (what, want) = rest.split_once(' ').unwrap_or((rest, ""));
                let a = &mut r.app;
                let got = match what {
                    "items" => a.items.iter().map(|i| format!("{} {}×{} {:?} {:?}", i.path.file_name().unwrap().to_string_lossy(), i.w, i.h, i.state, i.bad)).collect::<Vec<_>>().join("; "),
                    "links" => a.links.iter().map(|l| format!("{} “{}” {:?} {}", l.url, l.title, l.state, l.note)).collect::<Vec<_>>().join("; "),
                    "done" => a.items.iter().filter(|i| matches!(i.state, State::Done(..))).count().to_string() + "/" + &a.items.len().to_string(),
                    "toast" => a.toast.as_ref().map_or("none".into(), |t| t.text.clone()),
                    "over" => a.over.as_ref().map_or("none".into(), |o| o.1.clone()),
                    "scroll" => format!("{} of {}", a.scroll, a.most),
                    "view" => format!("{:?}", a.view),
                    "rec" => format!("{:?}", a.rec()),
                    "qr" => a.qr_now().what.text().unwrap_or_else(|e| e),
                    "sheet" => a.sheet.as_ref().map_or("none".into(), |s| s.title.clone()),
                    "history" => a.history.len().to_string(),
                    "zones" => a.u().zones.iter().map(|z| format!("{:?}", z.act)).collect::<Vec<_>>().join(" "),
                    "slow" => format!("{:.1} ms", r.slow * 1000.0),
                    s => panic!("nothing is known about {s}"),
                };
                if cmd == "say" {
                    println!("  {what}: {got}");
                } else if got == want || want.starts_with('~') && got.contains(&want[1..]) {
                    println!("  ok {what}: {got}");
                } else {
                    println!("  WRONG {what}: {got}, not {want}");
                    bad += 1;
                }
            }
            _ => panic!("not understood: {l}"),
        }
        r.frame();
        r.frame();
    }
    println!("{}", if bad == 0 { "all as expected".to_string() } else { format!("{bad} WRONG") });
    std::process::exit((bad > 0) as i32);
}
