//! Programs that run beside this one: ffmpeg and yt-dlp.

use crate::files::Res;
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::Duration;

/// Set to end what is running.
pub type Halt = Arc<AtomicBool>;
pub const HALTED: &str = "Cancelled.";

/// Where the app keeps the programs that came with it. An Android app would set its own.
pub fn own_tools() -> &'static RwLock<Vec<PathBuf>> {
    static AT: OnceLock<RwLock<Vec<PathBuf>>> = OnceLock::new();
    AT.get_or_init(|| {
        let here = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_path_buf()));
        RwLock::new(here.into_iter().flat_map(|d| [d.join("bin"), d.join("../Resources/bin")]).collect())
    })
}

/// Finds a program. What is opened from the Finder does not know the folders the Terminal knows.
pub fn tool(name: &str) -> Option<PathBuf> {
    let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let own = own_tools().read().map(|v| v.clone()).unwrap_or_default();
    let path = std::env::var_os("PATH").unwrap_or_default();
    let brew = if cfg!(target_os = "macos") { vec!["/opt/homebrew/bin", "/usr/local/bin"] } else { vec![] };
    let home = std::env::home_dir().map(|h| h.join(".adzim_downloader/venv/bin"));
    own.into_iter().chain(brew.into_iter().map(PathBuf::from)).chain(std::env::split_paths(&path)).chain(home).map(|d| d.join(&name)).find(|p| p.is_file())
}
/// An Android app sets this when it is done with unpacking its programs, well or not.
pub static UNPACKED: AtomicBool = AtomicBool::new(false);
/// A program that the work cannot do without. Only for threads that may wait.
pub fn need(name: &str) -> Res<PathBuf> {
    let mut at = tool(name);
    if cfg!(target_os = "android") {
        // right after an installation they are still being unpacked
        while at.is_none() && !UNPACKED.load(Relaxed) {
            std::thread::sleep(Duration::from_millis(250));
            at = tool(name);
        }
        at = at.or_else(|| tool(name));
    }
    at.ok_or_else(|| {
        let what = if name == "yt-dlp" { "yt-dlp ffmpeg" } else { "ffmpeg" };
        if cfg!(target_os = "android") { "WizLab could not unpack its helpers. Make some room on the phone, then open WizLab again.".into() } else if cfg!(target_os = "macos") { format!("This needs {name}. Install it in Terminal with: brew install {what}") } else { format!("{name} is missing. Install WizLab again.") }
    })
}

/// yt-dlp, like gallery-dl, is one file with all its parts packed inside, which Python would have to read and translate anew at every start.
/// Laid out in a folder it is translated only once. Gives that folder.
#[cfg_attr(not(any(test, target_os = "android")), allow(dead_code))]
fn unpacked(py: &std::path::Path, at: &std::path::Path) -> Option<PathBuf> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().ok()?;
    let at = at.canonicalize().ok()?;
    let m = at.metadata().ok()?;
    let all = at.parent()?.join(format!("{}.d", at.file_name()?.to_string_lossy()));
    let to = all.join(format!("{}-{}", m.len(), m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis()));
    if to.join("__main__.py").is_file() {
        return Some(to);
    }
    std::fs::create_dir_all(&all).ok()?;
    let new = tempfile::Builder::new().prefix(".new-").tempdir_in(&all).ok()?;
    let dir = new.path().join("d");
    run(Command::new(py).args(["-m", "zipfile", "-e"]).arg(&at).arg(&dir), &Halt::default()).ok()?;
    std::fs::rename(&dir, &to).ok()?;
    // an older one may still be at work; it goes the next time
    let old = |p: &PathBuf| p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() > 86400);
    std::fs::read_dir(&all).ok()?.flatten().map(|e| e.path()).filter(|p| *p != to && old(p)).for_each(|p| drop(std::fs::remove_dir_all(p)));
    Some(to)
}

/// How yt-dlp is started. On Android it is a script, and Python comes with the app.
pub fn yt_dlp(at: &std::path::Path) -> Command {
    if cfg!(target_os = "android") && let Some(py) = tool("python") {
        let at = unpacked(&py, at).unwrap_or(at.to_path_buf());
        let mut c = Command::new(py);
        c.arg(at);
        return c;
    }
    Command::new(at)
}

/// Where programs look for the ones they start: what is opened from the Finder is not told about Homebrew.
pub fn paths() -> std::ffi::OsString {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let more = if cfg!(target_os = "macos") { vec![PathBuf::from("/opt/homebrew/bin"), PathBuf::from("/usr/local/bin")] } else { vec![] };
    std::env::join_paths(std::env::split_paths(&path).chain(more)).unwrap_or(path)
}

/// A program of its own group, so that what it starts ends with it.
fn start(c: &mut Command) -> Res<Child> {
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(c, 0);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(c, 0x0800_0000); // no black window
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("{} could not start: {e}", c.get_program().to_string_lossy()))
}
fn end(c: &mut Child) {
    #[cfg(unix)]
    unsafe {
        libc::killpg(c.id() as i32, libc::SIGTERM);
        for _ in 0..40 {
            if matches!(c.try_wait(), Ok(Some(_))) {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        libc::killpg(c.id() as i32, libc::SIGKILL);
    }
    #[cfg(windows)]
    {
        let mut k = Command::new("taskkill");
        std::os::windows::process::CommandExt::creation_flags(&mut k, 0x0800_0000);
        let _ = k.args(["/T", "/F", "/PID", &c.id().to_string()]).stdout(Stdio::null()).stderr(Stdio::null()).status();
        let _ = c.kill();
    }
    let _ = c.wait();
}
fn drain(r: Option<impl Read + Send + 'static>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut v = vec![];
        if let Some(mut r) = r {
            let _ = r.read_to_end(&mut v);
        }
        v
    })
}

/// What a program complained about, and everything else it said there.
pub struct Wrong {
    pub halted: bool,
    pub text: String,
}
impl Wrong {
    pub fn last(&self) -> String {
        self.text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("It did not work.").trim().to_string()
    }
}

/// Waits for a program and gives what it wrote.
pub fn run(c: &mut Command, halt: &Halt) -> Result<Vec<u8>, Wrong> {
    let mut c = start(c).map_err(|text| Wrong { halted: false, text })?;
    let (o, e) = (drain(c.stdout.take()), drain(c.stderr.take()));
    let ok = wait(&mut c, halt)?;
    let (o, e) = (o.join().unwrap_or_default(), e.join().unwrap_or_default());
    if ok { Ok(o) } else { Err(Wrong { halted: false, text: String::from_utf8_lossy(&e).into_owned() }) }
}
fn wait(c: &mut Child, halt: &Halt) -> Result<bool, Wrong> {
    loop {
        if halt.load(Relaxed) {
            end(c);
            return Err(Wrong { halted: true, text: HALTED.into() });
        }
        match c.try_wait() {
            Ok(Some(s)) => return Ok(s.success()),
            Ok(None) => std::thread::sleep(Duration::from_millis(8)),
            Err(e) => return Err(Wrong { halted: false, text: e.to_string() }),
        }
    }
}

/// Hands over every line a program writes, while it runs.
pub fn follow(c: &mut Command, halt: &Halt, mut line: impl FnMut(&str)) -> Result<(), Wrong> {
    let mut c = start(c).map_err(|text| Wrong { halted: false, text })?;
    let (tx, rx) = channel();
    let (out, e) = (c.stdout.take(), drain(c.stderr.take()));
    std::thread::spawn(move || {
        let Some(out) = out else { return };
        for l in BufReader::new(out).split(b'\n').map_while(Result::ok) {
            if tx.send(String::from_utf8_lossy(&l).trim_end().to_string()).is_err() {
                return;
            }
        }
    });
    loop {
        if halt.load(Relaxed) {
            end(&mut c);
            return Err(Wrong { halted: true, text: HALTED.into() });
        }
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(l) => line(&l),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    let ok = wait(&mut c, halt)?;
    let e = e.join().unwrap_or_default();
    if ok { Ok(()) } else { Err(Wrong { halted: false, text: String::from_utf8_lossy(&e).into_owned() }) }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn lines_and_endings() {
        let halt = Halt::default();
        let sh = |s: &str| { let mut c = Command::new("sh"); c.args(["-c", s]); c };
        let mut got = vec![];
        assert!(follow(&mut sh("echo a; echo b"), &halt, |l| got.push(l.to_string())).is_ok());
        assert_eq!(got, ["a", "b"]);
        assert_eq!(run(&mut sh("echo bad >&2; exit 1"), &halt).err().unwrap().last(), "bad");
        let h = halt.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            h.store(true, Relaxed);
        });
        let t = std::time::Instant::now();
        assert!(follow(&mut sh("sleep 30 & sleep 30"), &halt, |_| {}).err().unwrap().halted);
        assert!(t.elapsed().as_secs() < 3);
    }

    #[test]
    #[cfg(unix)]
    fn a_program_of_python_is_laid_out_once() {
        let d = tempfile::tempdir().unwrap();
        let at = d.path().join("yt-dlp");
        std::fs::write(d.path().join("__main__.py"), "print(7)").unwrap();
        assert!(Command::new("python3").current_dir(d.path()).args(["-m", "zipfile", "-c", "yt-dlp", "__main__.py"]).status().unwrap().success());
        let py = std::path::Path::new("python3");
        let to = unpacked(py, &at).unwrap();
        assert!(to.starts_with(d.path().canonicalize().unwrap().join("yt-dlp.d")) && unpacked(py, &at).unwrap() == to);
        assert_eq!(run(Command::new(py).arg(&to), &Halt::default()).ok().unwrap(), b"7\n");
        std::fs::write(&at, "no zip").unwrap();
        assert!(unpacked(py, &at).is_none());
    }
}
