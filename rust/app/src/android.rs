//! Android: what `pack/android/java` tells this side, and what this side asks of it. One call each way, a word and its text.

use crate::Event;
use crate::app::{App, Ask, Press, View, Tool};
use crate::gfx::Rgb;
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use winit::error::EventLoopError;
use winit::event_loop::{EventLoop, EventLoopProxy};
use winit::platform::android::{EventLoopBuilderExtAndroid, activity::AndroidApp};
use winit::window::{Window, WindowAttributes};
use wizlab_engine::RgbaImage;

/// Between the parts of a text that holds more than one thing.
const AND: char = '\u{1}';

static JAVA: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();
static ACTIVITY: OnceLock<AndroidApp> = OnceLock::new();
/// What was said before there was anybody to hear it waits here.
static LINE: Mutex<(Option<EventLoopProxy<Event>>, Vec<Event>)> = Mutex::new((None, vec![]));
/// Which question the file picker answers.
static ASKED: Mutex<Option<Ask>> = Mutex::new(None);
/// 1: the phone is dark, 2: it does without movement.
static STATE: AtomicU8 = AtomicU8::new(0);

#[unsafe(no_mangle)]
extern "system" fn Java_com_adzim_wizlab_Main_said(mut env: JNIEnv, class: JClass, what: JString, text: JString) {
    if JAVA.get().is_none() && let (Ok(vm), Ok(c)) = (env.get_java_vm(), env.new_global_ref(class)) {
        let _ = JAVA.set((vm, c));
    }
    let mut read = |s: &JString| env.get_string(s).map(String::from).unwrap_or_default();
    let (what, text) = (read(&what), read(&text));
    match what.as_str() {
        "home" => return home(&text),
        "state" => STATE.store(text.starts_with('1') as u8 | (text.ends_with('1') as u8) << 1, Relaxed),
        _ => {}
    }
    let e = match what.as_str() {
        "files" => {
            let Some(ask) = ASKED.lock().ok().and_then(|mut a| a.take()) else { return };
            Event::Files(ask, paths(&text))
        }
        _ => Event::Said(what, text),
    };
    if let Ok(mut l) = LINE.lock() {
        match &l.0 {
            Some(p) => _ = p.send_event(e),
            None => l.1.push(e),
        }
    }
}
fn paths(s: &str) -> Vec<PathBuf> {
    s.split(AND).filter(|p| !p.is_empty()).map(PathBuf::from).collect()
}

/// Where everything is. This is called once, before the Rust side has a thread of its own.
fn home(text: &str) {
    let mut p = text.split(AND);
    let (Some(files), Some(cache), Some(out)) = (p.next(), p.next(), p.next()) else { return };
    let set = |k: &str, v: String| unsafe { std::env::set_var(k, v) };
    set("HOME", files.into());
    set("WIZLAB_HOME", format!("{files}/data"));
    set("WIZLAB_OUT", out.into());
    set("TMPDIR", format!("{cache}/tmp"));
    set("XDG_CACHE_HOME", cache.into());
    set("PATH", format!("{files}/bin:/system/bin"));
    // for Python and ffmpeg, which bring their own libraries
    set("PYTHONHOME", format!("{files}/tools/python/usr"));
    set("LD_LIBRARY_PATH", format!("{files}/tools/python/usr/lib:{files}/tools/ffmpeg/usr/lib"));
    set("SSL_CERT_FILE", format!("{files}/tools/python/usr/etc/tls/cert.pem"));
}

fn call(what: &str, text: &str) -> String {
    let go = || -> jni::errors::Result<String> {
        let Some((vm, class)) = JAVA.get() else { return Ok(String::new()) };
        let mut env = vm.attach_current_thread()?;
        let (a, b) = (JObject::from(env.new_string(what)?), JObject::from(env.new_string(text)?));
        let r = env.call_static_method(<&JClass>::from(class.as_obj()), "call", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;", &[JValue::Object(&a), JValue::Object(&b)]);
        if env.exception_check()? {
            env.exception_clear()?;
        }
        let r = JString::from(r?.l()?);
        Ok(env.get_string(&r)?.into())
    };
    go().unwrap_or_default()
}

/* ───────── what every system has, in its own way ───────── */

pub fn begin(app: AndroidApp) {
    let _ = ACTIVITY.set(app);
    let _ = wizlab_engine::update::INSTALLER.set(|apk| {
        // the installer of the phone reads it after this has returned
        let to = share()?.join("WizLab.apk");
        std::fs::copy(apk, &to).map_err(|e| e.to_string())?;
        call("install", &to.to_string_lossy());
        Ok(())
    });
}
fn share() -> Result<PathBuf, String> {
    let d = PathBuf::from(std::env::var_os("XDG_CACHE_HOME").unwrap_or_default()).join("share");
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    Ok(d)
}
pub fn event_loop() -> Result<EventLoop<Event>, EventLoopError> {
    let mut b = EventLoop::with_user_event();
    if let Some(a) = ACTIVITY.get() {
        b.with_android_app(a.clone());
    }
    b.build()
}
pub fn given() -> Vec<PathBuf> {
    vec![]
}
pub fn dress(a: WindowAttributes) -> WindowAttributes {
    a
}
/// The window exists, so what was said until now can be heard.
pub fn listen(line: &EventLoopProxy<Event>) {
    if let Ok(mut l) = LINE.lock() {
        l.0 = Some(line.clone());
        for e in std::mem::take(&mut l.1) {
            let _ = line.send_event(e);
        }
    }
}
pub struct Native {
    awake: AtomicU8,
}
impl Native {
    pub fn new(_line: EventLoopProxy<Event>) -> Native {
        Native { awake: AtomicU8::new(0) }
    }
    /// The screen stays on while there is work, because a phone that sleeps stops it.
    pub fn state(&self, idle: bool) {
        if self.awake.swap(!idle as u8, Relaxed) != !idle as u8 {
            call("awake", if idle { "0" } else { "1" });
        }
    }
    pub fn lights(&self, _w: &Window) -> bool {
        false
    }
    pub fn stretching(&self, _w: &Window) -> bool {
        false
    }
    pub fn paint(&self, _w: &Window, _bg: Rgb, dark: bool) {
        call("bars", if dark { "dark" } else { "light" });
    }
    pub fn zoom(&self, _w: &Window) {}
}
pub fn dark(_w: &Window) -> bool {
    STATE.load(Relaxed) & 1 != 0
}
pub fn ease() -> (bool, bool) {
    (STATE.load(Relaxed) & 2 != 0, false)
}
pub fn reveal(p: &Path) {
    call("open", &p.to_string_lossy());
}
pub fn fail(why: &str) {
    call("fail", why);
}
/// Ends at once: other threads may still hold what an orderly end takes apart.
pub fn end() -> ! {
    unsafe extern "C" {
        fn _exit(code: i32) -> !;
    }
    unsafe { _exit(0) }
}
pub fn typing(on: bool) {
    call("typing", if on { "1" } else { "0" });
}
pub fn leave() {
    call("home", "");
}
pub fn copy_text(s: String) {
    call("copy", &s);
}
pub fn copy_image(w: u32, h: u32, px: Vec<u8>) {
    if let (Some(i), Ok(d)) = (RgbaImage::from_raw(w, h, px), share()) {
        // another name every time, or the app that pastes it shows the one before
        let p = d.join(format!("WizLab {}.png", crate::store::now()));
        if i.save(&p).is_ok() {
            call("copy picture", &p.to_string_lossy());
        }
    }
}
/// Files, words and a picture, whatever is there.
pub fn clipboard() -> (Vec<PathBuf>, Option<String>, Option<wizlab_engine::DynamicImage>) {
    let s = call("paste", "");
    match s.chars().next() {
        Some('f') => (paths(&s[1..]), None, None),
        Some('t') if !s[1..].trim().is_empty() => (vec![], Some(s[1..].into()), None),
        _ => (vec![], None, None),
    }
}
/// New files are shown in the gallery and in other apps.
pub fn saved(p: &[PathBuf]) {
    call("saved", &p.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join(&AND.to_string()));
}
pub fn ask(ask: Ask, view: View) {
    let (images, videos) = ("image/*", "video/*");
    let kinds = match (ask, view) {
        (Ask::Files, View::Tool(t)) if t.has_files() && !t.takes(false) => videos.to_string(),
        (Ask::Files, View::Tool(t)) if t.has_files() && !t.takes(true) => images.to_string(),
        (Ask::Files, View::Tool(Tool::Qr | Tool::Color)) => images.to_string(),
        (Ask::Files, _) => format!("{images} {videos}"),
        (Ask::Folder, _) => return,
        _ => images.to_string(),
    };
    let keep = matches!(ask, Ask::Logo(_) | Ask::QrLogo);
    let many = ask == Ask::Files;
    if let Ok(mut a) = ASKED.lock() {
        *a = Some(ask);
    }
    call("pick", &format!("{}{AND}{}{AND}{kinds}", if keep { "keep" } else { "" }, if many { "many" } else { "one" }));
}

/// Something only a phone has. Gives back whether the look of the phone changed.
pub fn heard(app: &mut App, what: &str, text: &str, dpr: f32) -> bool {
    match what {
        "edges" => {
            let n: Vec<f32> = text.split(' ').filter_map(|v| v.parse::<f32>().ok()).map(|v| v / dpr).collect();
            if let [top, low, keys] = n[..] {
                app.edges(top, low, keys);
            }
        }
        "type" => app.text(text),
        "erase" => (0..text.parse().unwrap_or(1)).for_each(|_| app.key(Press::Back, None)),
        "enter" => app.key(Press::Enter, None),
        "given" => app.dropped(paths(text)),
        "link" => {
            app.end_typing();
            app.pasted(Some(text.into()), None);
        }
        "tools" => {
            wizlab_engine::proc::UNPACKED.store(true, std::sync::atomic::Ordering::Relaxed);
            app.tools_ready()
        }
        "sorry" => app.tell(match text {
            "read" => "A file could not be read.",
            "open" => "No app on this phone opens this file.",
            "pick" => "The file picker did not open.",
            _ => "That did not work on this phone.",
        }),
        "state" => return true,
        _ => {}
    }
    app.poke();
    false
}
