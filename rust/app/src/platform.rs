//! What belongs to the system: the window's frame, the menu bar, and files opened from outside.

use crate::Event;
#[cfg(target_os = "macos")]
use crate::app::{HUB, Op, Tool};
use crate::gfx::Rgb;
use std::path::{Path, PathBuf};
use winit::error::EventLoopError;
use winit::event_loop::{EventLoop, EventLoopProxy};
use winit::window::{Window, WindowAttributes};

#[cfg(target_os = "macos")]
pub use mac::*;
#[cfg(not(target_os = "macos"))]
pub use plain::*;

/// The menus of the Mac's menu bar: name, shortcut and command of every line; `-` is a line between groups.
#[cfg(target_os = "macos")]
fn bar() -> Vec<(&'static str, Vec<(&'static str, &'static str, Op)>)> {
    let line = ("-", "", Op::Nothing);
    let tools = HUB.into_iter().map(|t| (t.name(), "", Op::Open(t))).collect();
    vec![
        ("File", vec![
            ("Add Files…", "cmd+o", Op::Add),
            ("Clear the List", "", Op::Clear),
            line,
            ("Start or Stop", "cmd+r", Op::Run),
            ("Output Folder…", "", Op::Folder),
            ("Show Output Folder", "cmd+shift+o", Op::OpenFolder),
        ]),
        ("Edit", vec![("Paste", "cmd+v", Op::Paste), ("Find a Tool", "cmd+f", Op::Find)]),
        ("Tools", tools),
        ("View", vec![
            ("Overview", "cmd+1", Op::Home),
            ("QR Maker", "cmd+2", Op::Open(Tool::Qr)),
            ("Image Tools", "cmd+3", Op::Hub),
            ("Media Downloader", "cmd+4", Op::Open(Tool::Download)),
            ("Color Studio", "cmd+5", Op::Open(Tool::Color)),
            ("History", "cmd+6", Op::History),
            ("Settings", "cmd+,", Op::Settings),
            line,
            ("Light or Dark", "", Op::FlipLook),
        ]),
    ]
}

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use muda::accelerator::Accelerator;
    use muda::{AboutMetadata, Menu, MenuEvent, MenuItem, PredefinedMenuItem as Usual, Submenu};
    use objc2::rc::Retained;
    use objc2::ffi::class_addMethod;
    use objc2::runtime::{AnyObject, Imp, Sel};
    use objc2::{MainThreadMarker, sel};
    use objc2_app_kit::{NSApplication, NSApplicationTerminateReply, NSColor, NSView, NSWindow, NSWorkspace};
    use objc2_foundation::{NSArray, NSURL, NSUserDefaults, ns_string};
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    use std::sync::{Mutex, OnceLock};
    use winit::platform::macos::{EventLoopBuilderExtMacOS, WindowAttributesExtMacOS};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    static LINE: OnceLock<EventLoopProxy<Event>> = OnceLock::new();
    /// Nothing would be lost if the program ended now.
    static SAFE: AtomicBool = AtomicBool::new(true);
    /// Files that the Finder handed over and nobody has taken yet.
    static GIVEN: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);
    fn call(e: Event) {
        if let Some(l) = LINE.get() {
            let _ = l.send_event(e);
        }
    }
    pub fn given() -> Vec<PathBuf> {
        GIVEN.lock().map(|mut g| std::mem::take(&mut *g)).unwrap_or_default()
    }

    // The window library keeps an object of its own that macOS talks to, and it must stay in its place.
    // These two answers are added to it: files from the Finder, and whether the program may end.
    extern "C-unwind" fn open_urls(_: &AnyObject, _: Sel, _: &NSApplication, urls: &NSArray<NSURL>) {
        if let Ok(mut g) = GIVEN.lock() {
            g.extend(urls.iter().filter_map(|u| u.path()).map(|p| PathBuf::from(p.to_string())));
        }
        call(Event::Given);
    }
    extern "C-unwind" fn should_end(_: &AnyObject, _: Sel, _: &NSApplication) -> NSApplicationTerminateReply {
        if SAFE.load(Relaxed) {
            return NSApplicationTerminateReply::TerminateNow;
        }
        call(Event::Run(Op::Quit));
        NSApplicationTerminateReply::TerminateCancel
    }
    fn answer_system() {
        let Some(m) = MainThreadMarker::new() else { return };
        let app = NSApplication::sharedApplication(m);
        let Some(d) = app.delegate() else { return };
        let who: &AnyObject = (*d).as_ref();
        let class = std::ptr::from_ref(who.class()).cast_mut();
        unsafe {
            let f = std::mem::transmute::<extern "C-unwind" fn(&AnyObject, Sel, &NSApplication, &NSArray<NSURL>), Imp>(open_urls);
            class_addMethod(class, sel!(application:openURLs:), f, c"v@:@@".as_ptr());
            let f = std::mem::transmute::<extern "C-unwind" fn(&AnyObject, Sel, &NSApplication) -> NSApplicationTerminateReply, Imp>(should_end);
            class_addMethod(class, sel!(applicationShouldTerminate:), f, c"Q@:@".as_ptr());
        }
        // macOS notes what it can ask when the object is handed over, so it is handed over again
        app.setDelegate(Some(&d));
    }

    pub fn event_loop() -> Result<EventLoop<Event>, EventLoopError> {
        let mut b = EventLoop::with_user_event();
        b.with_default_menu(false);
        b.build()
    }

    pub fn dress(a: WindowAttributes) -> WindowAttributes {
        a.with_titlebar_transparent(true).with_title_hidden(true).with_fullsize_content_view(true).with_accepts_first_mouse(false)
    }

    fn ns(w: &Window) -> Option<Retained<NSWindow>> {
        let RawWindowHandle::AppKit(h) = w.window_handle().ok()?.as_raw() else { return None };
        let view: &NSView = unsafe { h.ns_view.cast().as_ref() };
        view.window()
    }

    /// The menu bar and the window's buttons. Lives as long as the program.
    pub struct Native {
        _menu: Menu,
    }

    impl Native {
        pub fn new(line: EventLoopProxy<Event>) -> Native {
            let _ = LINE.set(line.clone());
            answer_system();

            let menu = Menu::new();
            let about = AboutMetadata { name: Some("WizLab".into()), version: Some(env!("CARGO_PKG_VERSION").into()), credits: Some("Image, video, download and QR tools. Everything stays on this Mac.".into()), ..Default::default() };
            let quit = MenuItem::with_id("quit", "Quit WizLab", true, "cmd+q".parse().ok());
            let own = Submenu::new("WizLab", true);
            let _ = own.append_items(&[&Usual::about(None, Some(about)), &Usual::separator(), &Usual::services(None), &Usual::separator(), &Usual::hide(None), &Usual::hide_others(None), &Usual::show_all(None), &Usual::separator(), &quit]);
            let _ = menu.append(&own);
            let all = bar();
            for (i, (name, lines)) in all.iter().enumerate() {
                let sub = Submenu::new(name, true);
                for (k, (label, keys, _)) in lines.iter().enumerate() {
                    if *label == "-" {
                        let _ = sub.append(&Usual::separator());
                    } else {
                        let it = MenuItem::with_id(format!("{i}.{k}"), label, true, keys.parse::<Accelerator>().ok());
                        let _ = sub.append(&it);
                    }
                }
                if *name == "View" {
                    let _ = sub.append_items(&[&Usual::separator(), &Usual::fullscreen(None)]);
                }
                let _ = menu.append(&sub);
            }
            let window = Submenu::new("Window", true);
            let _ = window.append_items(&[&Usual::minimize(None), &Usual::zoom(None), &Usual::separator(), &Usual::bring_all_to_front(None)]);
            let _ = menu.append(&window);
            menu.init_for_nsapp();
            window.set_as_windows_menu_for_nsapp();
            MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
                let id = e.id().0.as_str();
                let op = if id == "quit" {
                    Some(Op::Quit)
                } else {
                    id.split_once('.').and_then(|(i, k)| Some(all.get(i.parse::<usize>().ok()?)?.1.get(k.parse::<usize>().ok()?)?.2))
                };
                if let Some(op) = op {
                    let _ = line.send_event(Event::Run(op));
                }
            }));
            Native { _menu: menu }
        }

        /// Remembers whether anything would be lost if the program ended now.
        pub fn state(&self, safe: bool) {
            SAFE.store(safe, Relaxed);
        }

        /// Whether the window's three buttons are there. They stay where macOS puts them, as in every other app.
        pub fn lights(&self, w: &Window) -> bool {
            w.fullscreen().is_none()
        }

        /// The person is pulling at the window's edge.
        pub fn stretching(&self, w: &Window) -> bool {
            ns(w).is_some_and(|w| w.inLiveResize())
        }

        /// The colour behind the picture, which shows for a moment while the window grows.
        pub fn paint(&self, w: &Window, bg: Rgb, _dark: bool) {
            if let Some(w) = ns(w) {
                w.setBackgroundColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(bg[0] as f64, bg[1] as f64, bg[2] as f64, 1.0)));
            }
        }

        /// A double click on the title bar does what the person chose in System Settings.
        pub fn zoom(&self, w: &Window) {
            let Some(win) = ns(w) else { return };
            let what = NSUserDefaults::standardUserDefaults().stringForKey(ns_string!("AppleActionOnDoubleClick")).map(|s| s.to_string());
            match what.as_deref() {
                Some("Minimize") => win.miniaturize(None),
                Some("None") => {}
                _ => win.performZoom(None),
            }
        }
    }

    /// Less motion, and less that can be seen through, if the person asked the system for that.
    pub fn ease() -> (bool, bool) {
        let w = NSWorkspace::sharedWorkspace();
        (w.accessibilityDisplayShouldReduceMotion(), w.accessibilityDisplayShouldReduceTransparency())
    }

    /// Shows a file in the Finder.
    pub fn reveal(p: &Path) {
        let mut c = std::process::Command::new("open");
        if !p.is_dir() {
            c.arg("-R");
        }
        let _ = c.arg(p).spawn();
    }
}

/// Only for checking the program on a computer without macOS.
#[cfg(not(target_os = "macos"))]
mod plain {
    use super::*;

    pub fn event_loop() -> Result<EventLoop<Event>, EventLoopError> {
        EventLoop::with_user_event().build()
    }
    pub fn given() -> Vec<PathBuf> {
        vec![]
    }
    pub fn dress(a: WindowAttributes) -> WindowAttributes {
        a
    }
    pub struct Native;
    impl Native {
        pub fn new(_line: EventLoopProxy<Event>) -> Native {
            Native
        }
        pub fn state(&self, _safe: bool) {}
        pub fn lights(&self, _w: &Window) -> bool {
            false
        }
        pub fn stretching(&self, _w: &Window) -> bool {
            false
        }
        pub fn paint(&self, _w: &Window, _bg: Rgb, _dark: bool) {}
        pub fn zoom(&self, w: &Window) {
            w.set_maximized(!w.is_maximized());
        }
    }
    pub fn ease() -> (bool, bool) {
        (false, false)
    }
    pub fn reveal(p: &Path) {
        println!("show {}", p.display());
    }
}
