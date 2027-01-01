//! Uses the program as a person would, without a window and without a graphics chip.

use crate::app::*;
use crate::store::{Look, Settings};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use wizlab_engine::{DynamicImage, RgbaImage, video::Video};

struct Hand {
    a: App,
    d: tempfile::TempDir,
}
impl Hand {
    fn new() -> Hand {
        let d = tempfile::tempdir().unwrap();
        let set = Settings { folder: d.path().join("out"), updates: false, look: Look::Dark, ..Default::default() };
        let mut a = App::new(set, 1.0, true, Arc::new(|| {}));
        a.resize(1280.0, 800.0);
        a.apply_look(true);
        Hand { a, d }
    }
    fn photo(&self, name: &str, w: u32, h: u32) -> PathBuf {
        let p = self.d.path().join(name);
        DynamicImage::ImageRgba8(RgbaImage::from_fn(w, h, |x, y| image::Rgba([(x * 255 / w) as u8, (y * 255 / h) as u8, 120, 255]))).to_rgb8().save(&p).unwrap();
        p
    }
    fn frame(&mut self) {
        self.a.now += 1.0 / 60.0;
        if self.a.step(1.0 / 60.0) {
            self.a.build();
        }
    }
    /// Goes on until it is so, or for too long.
    fn until(&mut self, what: &str, ok: impl Fn(&App) -> bool) {
        for _ in 0..3000 {
            self.frame();
            if ok(&self.a) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
        panic!("it never came to this: {what}");
    }
    fn press(&mut self, act: &str) {
        (0..40).for_each(|_| self.frame());
        let r = self.a.reach(act).unwrap_or_else(|| panic!("no {act} to press"));
        self.a.point(r.x + r.w / 2.0, r.y + r.h / 2.0);
        self.a.press();
        self.frame();
        self.a.release();
        self.frame();
    }
    fn write(&mut self, s: &str) {
        self.a.mods.cmd = true;
        self.a.key(Press::Char('a'), None);
        self.a.mods.cmd = false;
        s.chars().for_each(|c| self.a.key(Press::Char(c), Some(&c.to_string())));
        self.a.key(Press::Enter, None);
    }
    fn out(&self) -> Vec<String> {
        names(&self.d.path().join("out"))
    }
}
fn names(d: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

#[test]
fn every_page_can_be_drawn_at_every_size() {
    let mut h = Hand::new();
    let (a, b) = (h.photo("a.png", 300, 200), h.photo("a very long name that does not fit into its place at all, not even nearly.jpg", 90, 400));
    for with in [false, true] {
        if with {
            h.a.add(vec![a.clone(), b.clone(), "/nowhere/missing.png".into()]);
            h.a.add_links("https://example.com/1 https://example.com/2");
            h.until("the pictures are read", |a| a.items.iter().all(|i| i.img.is_some() || i.bad.is_some()));
        }
        for (w, hh) in [(880.0, 600.0), (1280.0, 800.0), (2560.0, 1400.0)] {
            h.a.resize(w, hh);
            for op in Tool::all().map(Op::Open).chain([Op::Home, Op::Hub, Op::History, Op::Settings]) {
                h.a.run(op);
                (0..4).for_each(|_| h.frame());
                // the whole page, also what is further down
                h.a.point(w / 2.0, hh / 2.0);
                h.a.wheel(0.0, 5000.0);
                h.frame();
                assert_eq!(h.a.scroll, h.a.most);
            }
        }
        h.a.run(Op::FlipLook);
    }
}

#[test]
fn a_recipe_starts_when_pictures_are_dropped_on_it() {
    let mut h = Hand::new();
    let (a, b) = (h.photo("kedai.png", 2600, 1300), h.photo("raya.jpg", 400, 300));
    let before = std::fs::read(&a).unwrap();
    // elsewhere, nothing starts by itself
    h.a.dropped(vec![a.clone()]);
    h.until("read", |a| a.items.iter().all(|i| i.img.is_some()));
    assert!(h.a.batch.is_none() && h.a.view == View::Hub && h.out().is_empty());
    h.a.run(Op::Clear);

    h.a.run(Op::Open(Tool::Recipes));
    h.frame();
    h.a.dropped(vec![a.clone(), b]);
    h.until("done", |a| a.items.iter().all(|i| matches!(i.state, State::Done(..))) && a.batch.is_none());
    assert_eq!(h.out(), ["kedai_WizLab.webp", "raya_WizLab.webp"]);
    assert_eq!(image::image_dimensions(h.d.path().join("raya.jpg")).unwrap(), (400, 300));
    let big = wizlab_engine::images::decode(&h.d.path().join("out/kedai_WizLab.webp")).unwrap();
    assert_eq!((big.width(), big.height()), (1920, 960));
    assert_eq!(std::fs::read(&a).unwrap(), before, "the original is only read");
}

#[test]
fn files_find_their_page_and_history_finds_them_again() {
    let mut h = Hand::new();
    let p = h.photo("kedai.png", 200, 100);
    h.a.dropped(vec![p.clone()]);
    assert_eq!(h.a.view, View::Hub);
    h.until("it is shown", |a| a.big.as_ref().is_some_and(|b| b.before.is_some()));
    h.press("Do(Open(Convert))");
    assert_eq!(h.a.items.len(), 1, "the tool has the same picture");

    // a list to choose from, with the mouse and with the keys
    h.press("Pick(0, Format, 3)");
    assert_eq!(h.a.rec().out.format.unwrap().name(), "JPEG");
    h.press("Menu(0, Format)");
    h.frame();
    h.a.key(Press::Up, None);
    assert_eq!(h.a.rec().out.format.unwrap().name(), "PNG");
    h.a.key(Press::Down, None);
    h.a.key(Press::Esc, None);
    assert!(h.a.menu.is_none() && h.a.view == View::Tool(Tool::Convert), "the list closes before the page does");
    h.press("Do(Run)");
    h.until("done", |a| a.batch.is_none() && matches!(a.items[0].state, State::Done(..)));
    assert_eq!(h.out(), ["kedai_WizLab.jpg"]);

    h.a.key(Press::Esc, None);
    assert_eq!(h.a.view, View::Hub);
    h.a.key(Press::Esc, None);
    assert_eq!(h.a.view, View::Home);
    assert!(h.a.recent.first().is_some_and(|f| f.ends_with("out/kedai_WizLab.jpg")), "{:?}", h.a.recent);

    h.a.run(Op::Clear);
    h.a.run(Op::History);
    h.press("Do(Reopen(0))");
    assert!(h.a.view == View::Tool(Tool::Convert) && h.a.items[0].path == p);
    h.a.run(Op::History);
    h.press("Do(Forget(0))");
    assert!(h.a.history.is_empty() && p.is_file() && h.out().len() == 1, "only the line goes away");

    // a video goes where videos are trimmed, even before it is read
    let v = h.d.path().join("klip.mp4");
    std::fs::write(&v, b"not really a video").unwrap();
    h.a.run(Op::Home);
    h.a.dropped(vec![v]);
    assert_eq!(h.a.view, View::Tool(Tool::Gif));
}

#[test]
fn new_pictures_in_a_watched_folder_are_worked_on() {
    let mut h = Hand::new();
    let w = h.d.path().join("masuk");
    std::fs::create_dir(&w).unwrap();
    std::fs::copy(h.photo("old.png", 50, 50), w.join("old.png")).unwrap();
    let new = h.photo("new.png", 60, 40);
    h.a.run(Op::Open(Tool::Recipes));
    h.a.picked(Ask::Watch, vec![w.clone()]);
    assert!(h.a.set.watching);
    (0..30).for_each(|_| { h.frame(); std::thread::sleep(std::time::Duration::from_millis(10)) });
    std::fs::copy(new, w.join("new.png")).unwrap();
    let out = h.d.path().join("out");
    h.until("the new picture is there", |_| names(&out) == ["new_WizLab.webp"]);
    assert_eq!(names(&w), ["new.png", "old.png"]);
}

#[test]
fn a_limit_and_new_names_are_typed() {
    let mut h = Hand::new();
    let p = h.photo("besar.jpg", 1800, 1200);
    h.a.run(Op::Open(Tool::Compress));
    h.a.add(vec![p]);
    h.press("Type(0, MostKb)");
    h.write("20");
    assert_eq!(h.a.rec().out.most, 20_000);
    h.until("read", |a| a.items[0].img.is_some());
    h.press("Do(Run)");
    h.until("done", |a| a.batch.is_none() && matches!(a.items[0].state, State::Done(..)));
    let n = std::fs::metadata(h.d.path().join("out/besar_WizLab.jpg")).unwrap().len();
    assert!(n <= 20_000 && n > 8_000, "{n}");

    h.a.run(Op::Open(Tool::Rename));
    h.press("Type(0, Names)");
    h.write("raya {nn}");
    h.press("Do(Run)");
    h.until("done", |a| a.batch.is_none() && matches!(a.items[0].state, State::Done(..)));
    assert_eq!(h.out(), ["besar_WizLab.jpg", "raya 01.jpg"]);
}

#[test]
fn the_password_of_the_wifi_is_not_kept() {
    let mut h = Hand::new();
    h.a.run(Op::Open(Tool::Qr));
    h.press("Pick(0, QrKind, 1)");
    h.press("Type(0, QrWifi)");
    h.write("Rumah");
    h.press("Type(0, QrPass)");
    h.write("rahsia123");
    assert_eq!(h.a.qr_now().what.text().unwrap(), "WIFI:T:WPA;S:Rumah;P:rahsia123;;");
    let kept = serde_json::to_string(&h.a.set).unwrap();
    assert!(kept.contains("Rumah") && !kept.contains("rahsia123"));
}

#[test]
fn a_film_strip_is_pulled() {
    if wizlab_engine::proc::tool("ffmpeg").is_none() {
        return;
    }
    let mut h = Hand::new();
    let p = h.d.path().join("klip.mp4");
    let ok = std::process::Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", "testsrc2=s=320x180:r=25:d=4", "-pix_fmt", "yuv420p"]).arg(&p).status().unwrap();
    assert!(ok.success());
    h.a.run(Op::Open(Tool::Video));
    h.a.add(vec![p]);
    h.until("read", |a| a.items[0].clip.is_some());
    (0..60).for_each(|_| h.frame());
    let at = |h: &mut Hand, n: &str| h.a.u().zones.iter().find(|z| format!("{:?}", z.act) == n).unwrap().r;
    let (end, all) = (at(&mut h, "TrimTo"), at(&mut h, "TrimAll"));
    h.a.point(end.x + end.w / 2.0, end.y + 10.0);
    h.a.press();
    h.a.point(end.x + end.w / 2.0 - all.w / 2.0, end.y + 10.0);
    h.frame();
    h.a.release();
    h.press("Do(Run)");
    h.until("done", |a| a.batch.is_none() && matches!(a.items[0].state, State::Done(..)));
    let v: Video = wizlab_engine::video::inspect(&h.d.path().join("out/klip_WizLab.mp4"), &Default::default()).unwrap();
    assert!((v.secs - 2.0).abs() < 0.25, "{}", v.secs);
}
