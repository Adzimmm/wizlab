//! WizLab: image, video, download and QR tools with controls of glass. This file is the window; everything in it is drawn and decided elsewhere.
#![cfg_attr(target_os = "android", allow(dead_code))] // windows are moved and resized elsewhere
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(target_os = "android")]
mod android;
mod app;
mod colors;
#[cfg(feature = "drive")]
mod drive;
mod gfx;
mod parts;
mod platform;
mod store;
#[cfg(test)]
mod tests;
mod tools;
mod ui;
mod views;
mod work;

use app::{App, Ask, Mods, Op, Press, Want};
use gfx::Rgb;
use gfx::gpu::{Gpu, Shown};
use platform::Native;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use store::Settings;
use ui::Cursor;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::window::{CursorIcon, Fullscreen, Theme, Window, WindowId};

const MAC: bool = cfg!(target_os = "macos");

/// What reaches the window from other threads and from the system.
pub enum Event {
    /// something happened elsewhere; look at it
    Wake,
    #[allow(dead_code)] // the menu bar of the Mac
    Run(Op),
    /// files were opened from outside
    #[allow(dead_code)]
    Given,
    #[allow(dead_code)] // dialogs are only on the Mac and on Windows
    Files(Ask, Vec<PathBuf>),
    /// the phone said something: a word, and its text
    #[cfg(target_os = "android")]
    Said(String, String),
}

struct Shell {
    line: EventLoopProxy<Event>,
    native: Native,
    given: Vec<PathBuf>,
    live: Option<Live>,
}

struct Live {
    app: App,
    window: Arc<Window>,
    /// gone for a moment while the graphics driver is being replaced
    gpu: Option<Gpu>,
    #[allow(dead_code)]
    line: EventLoopProxy<Event>,

    t0: Instant,
    last: Instant,
    /// pictures follow each other, so the time between them counts
    flowing: bool,
    /// seconds that have passed but were not shown yet
    owed: f32,
    /// seconds between two pictures of this screen
    beat: f32,
    due: Option<Instant>,
    looked: Instant,
    hidden: bool,

    size: (u32, u32),
    dpr: f32,
    pulled: bool,
    mods: ModifiersState,
    dropped: Vec<PathBuf>,
    /// a system dialog is open
    asking: bool,
    set: Settings,
    cursor: Cursor,
    bg: Rgb,
    /// the look that the window was told to have; none inside is the one of the system
    look: Option<Option<Theme>>,
    done: bool,
}

impl Live {
    fn new(el: &ActiveEventLoop, line: &EventLoopProxy<Event>, native: &Native, given: Vec<PathBuf>) -> Result<Live, String> {
        // what WizLab keeps up to date itself comes before what others installed
        if (MAC || cfg!(target_os = "android")) && let Ok(mut t) = wizlab_engine::proc::own_tools().write() {
            t.insert(0, store::helpers());
        }
        let set = Settings::load();
        let mut size = set.size.unwrap_or([1400.0, 880.0]);
        let mut attrs = Window::default_attributes().with_title("WizLab").with_visible(false).with_min_inner_size(LogicalSize::new(880.0, 600.0));
        if let Some(m) = el.primary_monitor().or_else(|| el.available_monitors().next()) {
            let room = m.size().to_logical::<f64>(m.scale_factor());
            size = [size[0].min(room.width - 24.0).max(880.0), size[1].min(room.height - 100.0).max(600.0)];
            if !MAC {
                let at = m.position().to_logical::<f64>(m.scale_factor());
                attrs = attrs.with_position(LogicalPosition::new(at.x + (room.width - size[0]) / 2.0, at.y + ((room.height - size[1]) / 2.0 - 30.0).max(0.0)));
            }
        }
        let attrs = attrs.with_inner_size(LogicalSize::new(size[0], size[1]));
        let window = Arc::new(el.create_window(platform::dress(attrs)).map_err(|e| format!("The window could not be opened: {e}"))?);
        let (s, dpr) = (window.inner_size(), window.scale_factor() as f32);
        let gpu = pollster::block_on(Gpu::new(Some(window.clone()), s.width, s.height)).map_err(|e| format!("WizLab draws with the graphics chip, and it cannot be used: {e}."))?;

        let l = line.clone();
        let mut app = App::new(set.clone(), dpr, !MAC, Arc::new(move || {
            let _ = l.send_event(Event::Wake);
        }));
        (app.w, app.h) = (s.width as f32 / dpr, s.height as f32 / dpr);
        app.lights = native.lights(&window);
        app.sys_dark = platform::dark(&window);
        app.apply_look(true);
        (app.u().calm, app.sys_solid) = platform::ease();
        app.greet();
        if !given.is_empty() {
            app.add(given);
        }
        let now = Instant::now();
        let mut l = Live {
            app, window, gpu: Some(gpu), line: line.clone(), t0: now, last: now, flowing: false, owed: 0.0, beat: 1.0 / 60.0, due: None, looked: now, hidden: false,
            size: (s.width, s.height), dpr, pulled: false, mods: ModifiersState::empty(), dropped: vec![], asking: false, set, cursor: Cursor::Arrow, bg: [-1.0; 3], look: None, done: false,
        };
        l.pace();
        l.dress(native);
        if !MAC {
            l.frame(native); // the window opens with its picture in it
        }
        l.window.set_visible(true);
        l.window.focus_window();
        l.window.request_redraw();
        Ok(l)
    }

    fn secs(&self) -> f64 {
        self.t0.elapsed().as_secs_f64()
    }
    /// How often this screen shows a new picture.
    fn pace(&mut self) {
        let hz = self.window.current_monitor().and_then(|m| m.refresh_rate_millihertz()).map_or(60.0, |m| m as f32 / 1000.0);
        self.beat = 1.0 / hz.clamp(30.0, 500.0);
    }

    /* ───────── pictures ───────── */

    fn frame(&mut self, native: &Native) {
        self.due = None;
        let seen = self.fit(native);
        let t = Instant::now();
        // time moves in whole beats of the screen, so a picture that was a little late does not make a jump
        let mut dt = self.beat;
        if self.flowing {
            self.owed += (t - self.last).as_secs_f32();
            dt *= (self.owed / self.beat).round().max(1.0);
            self.owed = (self.owed - dt).clamp(-self.beat, self.beat);
        } else {
            self.owed = 0.0;
        }
        self.last = t;
        self.app.now = self.secs();
        let draw = self.app.step(dt.min(0.05));
        let mut wait = None;
        if draw && seen && !self.hidden {
            self.app.build();
            match self.gpu.as_mut().map_or(Shown::Again, |g| g.show(&self.app.picture())) {
                Shown::Yes => {}
                Shown::Again => {
                    self.app.poke();
                    wait = Some(0.016);
                    if self.gpu.as_ref().is_none_or(|g| g.lost()) {
                        self.renew();
                        wait = Some(0.5);
                    }
                }
                Shown::Hidden => wait = Some(0.1),
            }
        }
        self.flowing = draw || self.app.need > 0;
        if self.flowing && seen && !self.hidden && wait.is_none() {
            self.window.request_redraw();
        } else if self.flowing || self.app.waiting() {
            // nothing on the screen holds the pace now, so the clock does
            self.due = Some(t + Duration::from_secs_f32(wait.unwrap_or(if self.hidden || !seen { 0.25 } else { 0.033 })));
        }
    }

    /// Follows the window's size and scale. False when there is nothing to draw on.
    fn fit(&mut self, native: &Native) -> bool {
        let (s, d) = (self.window.inner_size(), self.window.scale_factor() as f32);
        if s.width < 16 || s.height < 16 {
            return false; // put away on the taskbar; the work goes on
        }
        if (s.width, s.height) != self.size || d != self.dpr {
            (self.size, self.dpr) = ((s.width, s.height), d);
            self.app.u().d.text.set_dpr(d);
            if let Some(g) = &mut self.gpu {
                g.resize(s.width, s.height);
            }
            self.app.resize(s.width as f32 / d, s.height as f32 / d);
        }
        let lights = native.lights(&self.window);
        if lights != self.app.lights {
            self.app.lights = lights;
            self.app.poke();
        }
        let pulled = native.stretching(&self.window);
        if pulled != self.pulled {
            self.pulled = pulled;
            if let Some(g) = &self.gpu {
                g.in_step(pulled);
            }
        }
        true
    }

    /// The graphics driver was replaced or fell over: starts again with a new one.
    fn renew(&mut self) {
        self.gpu = None; // a window has room for only one
        if let Ok(g) = pollster::block_on(Gpu::new(Some(self.window.clone()), self.size.0, self.size.1)) {
            self.gpu = Some(g);
            self.app.u().d.text.wipe();
            self.app.all_photos();
        }
    }

    /// Keeps what the system draws around the picture in line with it.
    fn dress(&mut self, native: &Native) {
        let c = self.app.cursor();
        if c != self.cursor {
            self.cursor = c;
            self.window.set_cursor(match c {
                Cursor::Arrow => CursorIcon::Default,
                Cursor::Hand => CursorIcon::Pointer,
                Cursor::Sideways => CursorIcon::EwResize,
                Cursor::Text => CursorIcon::Text,
            });
        }
        native.state(self.app.batch.is_none());
        // the system draws the window's buttons for a light or a dark window, so it has to know which one this is
        let look = match self.app.set.look { store::Look::System => None, store::Look::Light => Some(Theme::Light), store::Look::Dark => Some(Theme::Dark) };
        if self.look != Some(look) {
            self.look = Some(look);
            self.window.set_theme(look);
            // a window with a look of its own is not told when the system changes
            let dark = platform::dark(&self.window);
            if look.is_none() && dark != self.app.sys_dark {
                self.app.sys_dark = dark;
                self.app.apply_look(false);
            }
        }
        let bg = gfx::Theme::at(self.app.mo.dark.v.clamp(0.0, 1.0), false, self.app.set.accent).bg;
        if bg != self.bg {
            self.bg = bg;
            native.paint(&self.window, bg, self.app.mo.dark.v > 0.5);
        }
    }

    /// Every two seconds: is there something to remember?
    fn look(&mut self) {
        self.looked = Instant::now();
        if !self.window.is_maximized() && self.window.fullscreen().is_none() && self.app.w > 100.0 {
            self.app.set.size = Some([self.app.w as f64, self.app.h as f64]);
        }
        if self.app.set != self.set {
            self.app.set.save();
            self.set = self.app.set.clone();
        }
        self.pace();
        if self.app.view == app::View::History {
            self.app.poke(); // “2 min ago” goes on
            self.window.request_redraw();
        }
    }

    fn event(&mut self, e: Event) {
        self.app.now = self.secs();
        match e {
            Event::Wake => {}
            Event::Run(op) => {
                if !self.asking {
                    self.app.run(op);
                }
            }
            Event::Given => self.app.dropped(platform::given()),
            Event::Files(ask, files) => {
                self.asking = false;
                self.app.picked(ask, files);
            }
            #[cfg(target_os = "android")]
            Event::Said(what, text) => {
                if platform::heard(&mut self.app, &what, &text, self.dpr) {
                    self.app.sys_dark = platform::dark(&self.window);
                    self.app.apply_look(false);
                    self.bg = [-1.0; 3];
                }
            }
        }
        self.window.request_redraw();
        if self.hidden && self.due.is_none() {
            self.due = Some(Instant::now());
        }
    }

    /* ───────── what the app asks for ───────── */

    fn wants(&mut self, el: &ActiveEventLoop, native: &Native) {
        while !self.app.wants.is_empty() {
            for w in std::mem::take(&mut self.app.wants) {
                match w {
                    Want::Files(ask) => self.ask_files(ask),
                    Want::MoveWindow => {
                        let _ = self.window.drag_window();
                        self.app.let_go();
                    }
                    Want::ZoomWindow => native.zoom(&self.window),
                    Want::FullScreen => self.window.set_fullscreen(if self.window.fullscreen().is_some() { None } else { Some(Fullscreen::Borderless(None)) }),
                    Want::Quit => {
                        self.done = true;
                        el.exit();
                    }
                    Want::Typing(on) => {
                        #[cfg(target_os = "android")]
                        platform::typing(on);
                        #[cfg(not(target_os = "android"))]
                        self.window.set_ime_allowed(on);
                    }
                    #[cfg(target_os = "android")]
                    Want::Saved(files) => platform::saved(&files),
                    #[cfg(target_os = "android")]
                    Want::Leave => platform::leave(),
                    #[cfg(not(target_os = "android"))]
                    Want::Saved(_) | Want::Leave => {}
                    Want::CopyText(s) => platform::copy_text(s),
                    Want::CopyImage(w, h, px) => platform::copy_image(w, h, px),
                    Want::Paste => {
                        let (files, text, img) = platform::clipboard();
                        if !files.is_empty() && self.app.typing.is_none() {
                            self.app.dropped(files);
                        } else {
                            self.app.pasted(text, img);
                        }
                    }
                    Want::Reveal(p) => platform::reveal(&p),
                }
            }
        }
        self.dress(native);
    }

    /// Opens a file dialog of the system. It is made here and waited for on another thread.
    #[cfg(any(target_os = "macos", windows))]
    fn ask_files(&mut self, ask: Ask) {
        use wizlab_engine::files::{OWN, SYSTEM, VIDEOS};
        if std::mem::replace(&mut self.asking, true) {
            return;
        }
        let d = rfd::AsyncFileDialog::new().set_parent(&*self.window);
        let line = self.line.clone();
        let wait = move |f: std::pin::Pin<Box<dyn Future<Output = Vec<rfd::FileHandle>> + Send>>| {
            let _ = std::thread::Builder::new().name("dialog".into()).spawn(move || {
                let files = pollster::block_on(f).iter().map(|f| f.path().to_path_buf()).collect();
                let _ = line.send_event(Event::Files(ask, files));
            });
        };
        let (images, all): (Vec<&str>, Vec<&str>) = (OWN.iter().chain(SYSTEM).copied().collect(), OWN.iter().chain(SYSTEM).chain(VIDEOS).copied().collect());
        match ask {
            Ask::Files => {
                let (name, kinds) = match self.app.view {
                    app::View::Tool(t) if t.has_files() && !t.takes(false) => ("Videos", VIDEOS.to_vec()),
                    app::View::Tool(t) if t.has_files() && !t.takes(true) => ("Pictures", images),
                    _ => ("Pictures and videos", all),
                };
                let f = d.set_title("Add files").add_filter(name, &kinds).pick_files();
                wait(Box::pin(async move { f.await.unwrap_or_default() }));
            }
            Ask::Logo(_) | Ask::QrLogo => {
                let f = d.set_title("Choose a logo").add_filter("Pictures", &images).pick_file();
                wait(Box::pin(async move { f.await.into_iter().collect() }));
            }
            Ask::Picture => {
                let f = d.set_title("Choose a picture").add_filter("Pictures", &images).pick_file();
                wait(Box::pin(async move { f.await.into_iter().collect() }));
            }
            Ask::Folder => {
                let f = d.set_title("Choose where new files go").pick_folder();
                wait(Box::pin(async move { f.await.into_iter().collect() }));
            }
        }
    }
    #[cfg(target_os = "android")]
    fn ask_files(&mut self, ask: Ask) {
        platform::ask(ask, self.app.view);
    }
    #[cfg(not(any(target_os = "macos", windows, target_os = "android")))]
    fn ask_files(&mut self, ask: Ask) {
        println!("a dialog would open: {ask:?}");
    }

    /* ───────── hands ───────── */

    fn hand(&self) -> Mods {
        let m = self.mods;
        Mods { shift: m.shift_key(), cmd: if MAC { m.super_key() } else { m.control_key() }, alt: m.alt_key() }
    }

    fn key(&mut self, e: KeyEvent) {
        if e.state == ElementState::Released {
            return;
        }
        let mut hand = self.hand();
        // AltGr writes letters on many keyboards and must not start commands
        if !MAC && hand.cmd && hand.alt && e.text.is_some() {
            (hand.cmd, hand.alt) = (false, false);
        }
        self.app.mods = hand;
        if e.logical_key == Key::Named(NamedKey::BrowserBack) {
            return self.app.back();
        }
        let key = match &e.logical_key {
            Key::Named(n) => match n {
                NamedKey::Enter => Press::Enter,
                NamedKey::Escape => Press::Esc,
                NamedKey::Tab => Press::Tab,
                NamedKey::Backspace => Press::Back,
                NamedKey::Delete => Press::Delete,
                NamedKey::ArrowLeft => Press::Left,
                NamedKey::ArrowRight => Press::Right,
                NamedKey::ArrowUp => Press::Up,
                NamedKey::ArrowDown => Press::Down,
                NamedKey::Home => Press::Home,
                NamedKey::End => Press::End,
                NamedKey::PageUp => Press::PageUp,
                NamedKey::PageDown => Press::PageDown,
                NamedKey::Space => Press::Char(' '),
                NamedKey::F11 => Press::Full,
                _ => Press::Other,
            },
            Key::Character(s) => match s.chars().next() {
                // shortcuts work while the keyboard writes another script
                Some(c) if hand.cmd && !c.is_ascii() => Press::Char(match e.physical_key {
                    PhysicalKey::Code(k) => letter(k).unwrap_or(c),
                    _ => c,
                }),
                Some(c) => Press::Char(c),
                None => Press::Other,
            },
            _ => Press::Other,
        };
        self.app.key(key, e.text.as_deref());
        self.app.mods = self.hand();
    }

    fn window_event(&mut self, e: WindowEvent) {
        self.app.now = self.secs();
        self.app.mods = self.hand();
        let d = self.dpr as f64;
        match e {
            WindowEvent::CloseRequested => self.app.run(Op::Quit),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.hidden = false;
                self.app.poke();
            }
            WindowEvent::Occluded(h) => {
                self.hidden = h;
                self.app.poke();
            }
            WindowEvent::Focused(true) => {
                (self.app.u().calm, self.app.sys_solid) = platform::ease();
                self.app.poke();
            }
            WindowEvent::Focused(false) => {
                self.mods = ModifiersState::empty();
                self.app.let_go();
                self.app.leave();
            }
            WindowEvent::ThemeChanged(t) => {
                self.app.sys_dark = t == Theme::Dark;
                self.app.apply_look(false);
                (self.bg, self.look) = ([-1.0; 3], None);
            }
            WindowEvent::ModifiersChanged(m) => {
                self.mods = m.state();
                self.app.mods = self.hand();
            }
            WindowEvent::CursorMoved { position: p, .. } => self.app.point((p.x / d) as f32, (p.y / d) as f32),
            WindowEvent::CursorLeft { .. } => self.app.leave(),
            // one finger is enough for everything here
            WindowEvent::Touch(t) if t.id == 0 => {
                let (x, y) = ((t.location.x / d) as f32, (t.location.y / d) as f32);
                match t.phase {
                    TouchPhase::Started => self.app.touch_down(x, y),
                    TouchPhase::Moved => self.app.touch_move(x, y),
                    TouchPhase::Ended => self.app.touch_up(x, y),
                    TouchPhase::Cancelled => self.app.touch_lost(),
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                if state == ElementState::Pressed { self.app.press() } else { self.app.release() }
            }
            WindowEvent::MouseWheel { delta, .. } => match delta {
                MouseScrollDelta::LineDelta(x, y) => self.app.wheel(-x * 64.0, -y * 64.0),
                MouseScrollDelta::PixelDelta(p) => self.app.wheel((-p.x / d) as f32, (-p.y / d) as f32),
            },
            WindowEvent::KeyboardInput { event, .. } => self.key(event),
            WindowEvent::Ime(Ime::Commit(s)) => self.app.text(&s),
            WindowEvent::HoveredFile(_) => {
                self.app.dropping = true;
                self.app.poke();
            }
            WindowEvent::HoveredFileCancelled => {
                self.app.dropping = false;
                self.app.poke();
            }
            WindowEvent::DroppedFile(p) => self.dropped.push(p),
            _ => return,
        }
        self.window.request_redraw();
    }

    /// Files are dropped one by one; they belong together.
    fn drop_files(&mut self) {
        if !self.dropped.is_empty() {
            let files = std::mem::take(&mut self.dropped);
            self.app.now = self.secs();
            self.app.dropped(files);
            self.window.focus_window();
            self.window.request_redraw();
        }
    }
}

/// The letter that a key has on most keyboards.
fn letter(k: KeyCode) -> Option<char> {
    format!("{k:?}").strip_prefix("Key").and_then(|s| s.chars().next()).map(|c| c.to_ascii_lowercase())
}

impl ApplicationHandler<Event> for Shell {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if let Some(l) = &mut self.live {
            // a phone takes the screen away and gives it back
            if l.gpu.is_none() {
                l.hidden = false;
                l.renew();
                l.app.greet(); // a phone keeps the app for days, so this is the start of it
                l.app.poke();
                l.window.request_redraw();
            }
            return;
        }
        self.given.extend(platform::given());
        match Live::new(el, &self.line, &self.native, std::mem::take(&mut self.given)) {
            Ok(l) => {
                self.live = Some(l);
                #[cfg(target_os = "android")]
                platform::listen(&self.line);
            }
            Err(e) => {
                eprintln!("{e}");
                #[cfg(target_os = "android")]
                return platform::fail(&e); // Java says it, and ends the program
                #[cfg(any(target_os = "macos", windows))]
                rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("WizLab cannot start").set_description(e).show();
                #[cfg(not(target_os = "android"))]
                el.exit();
            }
        }
    }
    fn suspended(&mut self, _: &ActiveEventLoop) {
        if cfg!(target_os = "android") && let Some(l) = &mut self.live {
            (l.gpu, l.hidden) = (None, true);
            l.app.touch_lost();
            // the system may end the program now without a word
            l.app.keep();
            l.due = Some(Instant::now());
        }
    }
    fn user_event(&mut self, el: &ActiveEventLoop, e: Event) {
        if let Some(l) = &mut self.live {
            l.event(e);
            l.wants(el, &self.native);
        }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        let Some(l) = &mut self.live else { return };
        if e == WindowEvent::RedrawRequested { l.frame(&self.native) } else { l.window_event(e) }
        l.wants(el, &self.native);
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let Some(l) = &mut self.live else { return };
        l.drop_files();
        let now = Instant::now();
        if l.due.is_some_and(|d| d <= now) {
            l.due = None;
            // a hidden window is not asked to draw, and the work has to go on
            if l.hidden { l.frame(&self.native) } else { l.window.request_redraw() }
        }
        if l.looked + Duration::from_secs(2) <= now {
            l.look();
        }
        l.wants(el, &self.native);
        let next = l.looked + Duration::from_secs(2);
        el.set_control_flow(ControlFlow::WaitUntil(l.due.map_or(next, |d| d.min(next))));
    }
    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Some(mut l) = self.live.take() && !l.done {
            l.app.close_down(); // the system ends the program
        }
    }
}

#[cfg(not(target_os = "android"))]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(feature = "drive")]
    if args.first().is_some_and(|a| a == "--drive") {
        drive::run(&args[1]);
        return;
    }
    run(args.into_iter().map(PathBuf::from).filter(|p| p.exists()).collect());
}
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    platform::begin(app);
    run(vec![]);
    platform::end(); // one program has one window; the next one starts afresh
}

fn run(given: Vec<PathBuf>) {
    // what went wrong is written down, because a window has no other place to say it
    let old = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        store::note_crash(&p.to_string());
        old(p);
    }));
    let el = match platform::event_loop() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("no window system: {e}");
            return;
        }
    };
    let line = el.create_proxy();
    let native = Native::new(line.clone());
    let _ = el.run_app(&mut Shell { line, native, given, live: None });
}
