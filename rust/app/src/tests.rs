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
fn the_qr_maker_has_a_place_of_its_own() {
    let mut h = Hand::new();
    h.press("Do(Card(0))");
    assert!(h.a.view == View::Tool(Tool::Qr) && h.a.rail_at() == 1 && !HUB.contains(&Tool::Qr));
    h.press("Type(0, QrLink)");
    h.write("kedai.com");
    h.until("the code is drawn", |a| a.qr_img.is_some());
    h.press("Do(Run)");
    assert_eq!(h.out(), ["QR link.png"]);
    h.a.key(Press::Esc, None);
    assert_eq!(h.a.view, View::Home);
    h.a.mods.cmd = true;
    h.a.key(Press::Char('2'), None);
    assert_eq!(h.a.view, View::Tool(Tool::Qr));
}

#[test]
fn the_rail_begins_under_the_buttons_of_the_window() {
    let mut h = Hand::new();
    for (lights, y) in [(true, 38.0), (false, 8.0)] {
        h.a.lights = lights;
        h.a.build();
        assert!(h.a.g.rail.y == y && h.a.g.rail.bottom() == 792.0);
    }
}

#[test]
fn settings_of_an_older_version_are_still_read() {
    let old = r#"{"accent": 3, "suffix": "_x", "recipes": [{"name": "Web ready", "steps": [{"Resize": 1920}]}], "recipe": 0, "at_once": true, "watch": "/a", "watching": true, "watch_with": 0}"#;
    let s: Settings = serde_json::from_str(old).unwrap();
    assert!(s.accent == 3 && s.suffix == "_x");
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
    assert_eq!(h.out(), ["kedai_wizeditted.jpg"]);

    h.a.key(Press::Esc, None);
    assert_eq!(h.a.view, View::Hub);
    h.a.key(Press::Esc, None);
    assert_eq!(h.a.view, View::Home);
    assert!(h.a.recent.first().is_some_and(|f| f.ends_with("out/kedai_wizeditted.jpg")), "{:?}", h.a.recent);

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
    let n = std::fs::metadata(h.d.path().join("out/besar_wizeditted.jpg")).unwrap().len();
    assert!(n <= 20_000 && n > 8_000, "{n}");

    h.a.run(Op::Open(Tool::Rename));
    h.press("Type(0, Names)");
    h.write("raya {nn}");
    h.press("Do(Run)");
    h.until("done", |a| a.batch.is_none() && matches!(a.items[0].state, State::Done(..)));
    assert_eq!(h.out(), ["besar_wizeditted.jpg", "raya 01.jpg"]);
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
    let v: Video = wizlab_engine::video::inspect(&h.d.path().join("out/klip_wizeditted.mp4"), &Default::default()).unwrap();
    assert!((v.secs - 2.0).abs() < 0.25, "{}", v.secs);
}

/* ───────── colors ───────── */

fn color_at(h: &Hand) -> String {
    h.a.color_at(0).to_string()
}

#[test]
fn a_color_is_found_changed_and_copied() {
    let mut h = Hand::new();
    h.press("Do(Card(3))");
    assert!(h.a.view == View::Tool(Tool::Color) && h.a.rail_at() == 4);
    h.press("Type(0, ColorCode)");
    h.write("hsl(220, 60%, 50%)");
    assert_eq!(color_at(&h), "#3366CC");
    // a part of a name leads to the best one
    h.press("Type(0, ColorCode)");
    h.write("rebecca");
    assert_eq!(color_at(&h), "#663399");
    h.press("Do(Color(Back))");
    assert_eq!(color_at(&h), "#3366CC");
    // a name that is offered can be pressed
    h.press("Type(0, ColorCode)");
    h.a.mods.cmd = true;
    h.a.key(Press::Char('a'), None);
    h.a.mods.cmd = false;
    "toma".chars().for_each(|c| h.a.key(Press::Char(c), Some(&c.to_string())));
    h.press("Do(Color(Take(0, 16737095)))");
    assert_eq!((color_at(&h).as_str(), h.a.typing), ("#FF6347", None));
    h.press("Do(Color(CopyCode(1)))");
    assert!(h.a.wants.contains(&Want::CopyText("rgb(255, 99, 71)".into())));
    // the hue survives a visit to black
    for (at, want) in [(0.0, "#000000"), (1.0, "#FF6347")] {
        let r = h.a.reach("Slide(2, ColorMix)").unwrap();
        h.a.point(r.x + 10.0 + at * (r.w - 20.0), r.y + 13.0);
        h.a.press();
        h.a.release();
        h.frame();
        assert_eq!(color_at(&h), want);
    }
    // the right edge of the wheel is red
    let r = h.a.reach("Wheel").unwrap();
    h.a.point(r.right() - 6.0, r.y + r.h / 2.0);
    h.a.press();
    h.a.release();
    assert_eq!(color_at(&h), "#FF0000");
}

#[test]
fn a_pair_is_made_readable_and_put_back() {
    let mut h = Hand::new();
    h.a.run(Op::Open(Tool::Color));
    h.press("Do(Color(Check))");
    let before = h.a.set.color.pair;
    for goal in 0..3 {
        h.press(&format!("Pick(0, ColorGoal, {goal})"));
        h.press("Do(Color(Fix))");
        let c = (h.a.color_at(1), h.a.color_at(2));
        assert!(wizlab_engine::color::contrast(c.0, c.1) >= [3.0, 4.5, 7.0][goal]);
        h.press("Do(Color(Fix))");
        assert_eq!(h.a.set.color.pair, before);
    }
    h.press("Do(Color(Swap))");
    assert_eq!(h.a.set.color.pair, [before[1], before[0]]);
}

#[test]
fn colors_are_picked_from_a_picture_and_exported() {
    let mut h = Hand::new();
    let p = h.photo("a.png", 300, 200);
    h.a.run(Op::Open(Tool::Color));
    h.a.dropped(vec![p]);
    h.until("the picture is read", |a| a.pad.photo.is_some());
    assert!(h.a.items.is_empty());
    (0..5).for_each(|_| h.frame());
    let r = h.a.reach("Picture").unwrap();
    h.a.point(r.x + 2.0, r.y + 2.0);
    h.a.press();
    h.a.point(r.right() - 1.0, r.y + 1.0);
    h.a.release();
    let c = h.a.color_at(0).0;
    assert!(c[0] > 245 && c[1] < 8 && c[2] == 120, "{c:?}");
    h.press("Pick(0, ColorTab, 4)");
    h.press("Pick(0, ColorFrom, 2)");
    h.press("Flip(1, ColorGroup)");
    h.press("Do(Color(CopyExport))");
    let want = format!(":root {{\n  --color-main: {};\n}}", h.a.color_at(0));
    assert!(h.a.wants.contains(&Want::CopyText(want)));
    let bad = h.d.path().join("bad.png");
    std::fs::write(&bad, "no picture").unwrap();
    h.a.dropped(vec![bad]);
    h.until("it is refused", |a| a.pad.photo_bad.is_some());
    assert!(h.a.pad.photo.is_some());
}

#[test]
fn every_page_of_colors_can_be_drawn() {
    let mut h = Hand::new();
    h.a.run(Op::Open(Tool::Color));
    for (w, hh) in [(880.0, 600.0), (1280.0, 800.0), (2560.0, 1400.0)] {
        h.a.resize(w, hh);
        for c in ["#70E6D2", "#000000", "#FFFFFF", "#808080", "#010102", "#0000FF"] {
            h.a.set_color(0, wizlab_engine::color::parse(c).unwrap());
            for t in 0..5 {
                h.a.pick_tab(t);
                h.frame();
                h.a.point(w / 2.0, hh / 2.0);
                h.a.wheel(0.0, 1e6);
                h.frame();
                assert_eq!(h.a.scroll, h.a.most);
            }
        }
    }
    h.a.pick_tab(3);
    h.press("Pick(0, ColorFamily, 8)");
    h.press("Type(0, ColorFind)");
    "café".chars().for_each(|c| h.a.key(Press::Char(c), Some(&c.to_string())));
    (0..3).for_each(|_| h.frame());
    assert!(h.a.reach("Do(Color(Copy(4929057)))").is_none() && h.a.u().zones.iter().any(|z| matches!(z.act, Act::Do(Op::Color(ColorOp::Copy(_))))));
}
