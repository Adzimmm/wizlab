//! Newer versions, from the releases on GitHub. Only the list of versions is asked for; nothing about the person is sent.

use crate::files::*;
use crate::proc::{self, Halt};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
#[cfg(not(target_os = "android"))]
use std::process::Command;

const LIST: &str = "https://api.github.com/repos/Adzimmm/wizlab/releases?per_page=30";
/// The Swift and Electron apps are released in the same place, so these have a name of their own.
const TAG: &str = "rust-v";
/// How this system puts a new version in place, where that is not for the engine to know. An Android app sets it.
pub static INSTALLER: std::sync::OnceLock<fn(&Path) -> Res<()>> = std::sync::OnceLock::new();

#[derive(Clone, PartialEq, Debug)]
pub struct Update {
    pub version: String,
    pub notes: String,
    pub url: String,
    pub sha256: String,
    pub bytes: u64,
}

/// Reads a list of versions.
pub(crate) fn read(url: &str, halt: &Halt) -> Res<Vec<u8>> {
    #[cfg(target_os = "android")]
    {
        let mut v = vec![];
        crate::net::get(url, "WizLab", &[], 30, 20_000_000, halt, &mut v).map_err(sorry)?;
        Ok(v)
    }
    #[cfg(not(target_os = "android"))]
    curl(&["--max-time", "30", url], halt)
}
fn save(url: &str, to: &Path, halt: &Halt) -> Res<()> {
    #[cfg(target_os = "android")]
    return crate::net::get(url, "WizLab", &[], 3600, 1_000_000_000, halt, &mut std::fs::File::create(to).map_err(|e| e.to_string())?).map(|_| ()).map_err(sorry);
    #[cfg(not(target_os = "android"))]
    curl(&["--output", &to.to_string_lossy(), url], halt).map(|_| ())
}
#[cfg(target_os = "android")]
fn sorry(e: String) -> String {
    if e == proc::HALTED { e } else { "The update server could not be reached. Check your connection.".into() }
}
#[cfg(not(target_os = "android"))]
fn curl(args: &[&str], halt: &Halt) -> Res<Vec<u8>> {
    // both systems come with it
    let c = if cfg!(target_os = "macos") { "/usr/bin/curl" } else { "curl" };
    proc::run(Command::new(c).args(["-fsSL", "--proto", "=https", "--proto-redir", "=https", "--connect-timeout", "15", "-A", "WizLab"]).args(args), halt).map_err(|e| if e.halted { e.text } else { "The update server could not be reached. Check your connection.".into() })
}

pub fn check(current: &str, halt: &Halt) -> Res<Option<Update>> {
    let list = read(LIST, halt)?;
    newest(&list, current, std::env::consts::OS)
}

fn number(v: &str) -> Option<[u32; 3]> {
    let mut n = v.split('.').map(|p| p.parse().ok());
    let r = [n.next()??, n.next()??, n.next()??];
    n.next().is_none().then_some(r)
}

/// The newest release that is newer than this one and has a file for this system.
pub fn newest(list: &[u8], current: &str, os: &str) -> Res<Option<Update>> {
    let v: serde_json::Value = serde_json::from_slice(list).map_err(|_| "The list of versions could not be read.")?;
    let now = number(current).ok_or("This version has no number.")?;
    let all = v.as_array().ok_or("The list of versions could not be read.")?;
    Ok(all
        .iter()
        .filter(|r| r["draft"] != true && r["prerelease"] != true)
        .filter_map(|r| {
            let version = r["tag_name"].as_str()?.strip_prefix(TAG)?;
            let n = number(version).filter(|n| *n > now)?;
            let want = asset(version, os);
            let a = r["assets"].as_array()?.iter().find(|a| a["name"] == want.as_str())?;
            let url = a["browser_download_url"].as_str().filter(|u| u.starts_with("https://github.com/Adzimmm/wizlab/releases/download/"))?;
            // without a checksum there is no way to know that the file arrived whole
            let sum = a["digest"].as_str()?.strip_prefix("sha256:")?;
            Some((n, Update { version: version.into(), notes: r["body"].as_str().unwrap_or("").into(), url: url.into(), sha256: sum.to_lowercase(), bytes: a["size"].as_u64().unwrap_or(0) }))
        })
        .max_by_key(|(n, _)| *n)
        .map(|(_, u)| u))
}
/// What the file of a release is called; the packaging scripts use the same names.
pub fn asset(version: &str, os: &str) -> String {
    match os {
        "windows" => format!("WizLab-Setup-{version}.exe"),
        "android" => format!("WizLab-{version}-android.apk"),
        _ => format!("WizLab-{version}-mac-arm64.zip"),
    }
}

/// Fetches the file and makes sure that it is the one that was published.
pub fn fetch(u: &Update, dir: &Path, halt: &Halt) -> Res<PathBuf> {
    let to = dir.join(u.url.rsplit('/').next().unwrap_or("update"));
    save(&u.url, &to, halt)?;
    verify(&to, &u.sha256)?;
    Ok(to)
}
pub fn verify(p: &Path, sum: &str) -> Res<()> {
    let mut f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h).map_err(|e| e.to_string())?;
    let got: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if got == sum { Ok(()) } else { Err("The update did not arrive whole, so it was not installed. Try again.".into()) }
}

/// Puts the new version in the place of this one, and starts it when this program has ended.
#[cfg(target_os = "macos")]
pub fn install(file: &Path, halt: &Halt) -> Res<()> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let app = exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).ok_or("Only the installed app can update itself.")?;
    let home = app.parent().ok_or("Only the installed app can update itself.")?;
    let sorry = "WizLab cannot replace itself here. Move it to the Applications folder, open it from there and try again.";
    // beside the app, so that the swap is one rename
    let dir = tempfile::Builder::new().prefix(".wizlab-update-").tempdir_in(home).map_err(|_| sorry)?;
    let go = |c: &mut Command| proc::run(c, halt).map_err(|e| e.last());
    go(Command::new("/usr/bin/ditto").args(["-x", "-k"]).arg(file).arg(dir.path()))?;
    let new = std::fs::read_dir(dir.path()).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "app")).ok_or("The update holds no app.")?;
    go(Command::new("/usr/bin/codesign").args(["--verify", "--deep", "--strict"]).arg(&new))?;
    let old = dir.path().join("previous");
    std::fs::rename(app, &old).map_err(|_| sorry)?;
    if let Err(e) = std::fs::rename(&new, app) {
        let _ = std::fs::rename(&old, app);
        return Err(format!("The update could not be put in place: {e}"));
    }
    later(Command::new("/bin/sh").args(["-c", "while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; exec /usr/bin/open \"$2\"", "sh", &std::process::id().to_string()]).arg(app))
}
#[cfg(windows)]
pub fn install(file: &Path, _halt: &Halt) -> Res<()> {
    // the installer waits for this program to end, and opens the new one
    let keep = std::env::temp_dir().join(file.file_name().unwrap_or_default());
    std::fs::copy(file, &keep).map_err(|e| e.to_string())?;
    later(Command::new(keep).args(["/S", "/UPDATE"]))
}
#[cfg(not(any(target_os = "macos", windows)))]
pub fn install(file: &Path, _halt: &Halt) -> Res<()> {
    INSTALLER.get().map_or(Err("Updates are installed by your system here.".into()), |go| go(file))
}
#[cfg(any(target_os = "macos", windows))]
fn later(c: &mut Command) -> Res<()> {
    c.spawn().map(|_| ()).map_err(|e| format!("The new version could not start: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_right_release() {
        let a = |tag: &str, name: &str, more: &str| format!(r#"{{"tag_name":"{tag}","draft":false,"prerelease":false,"body":"b","assets":[{{"name":"{name}","size":5,"browser_download_url":"https://github.com/Adzimmm/wizlab/releases/download/{tag}/{name}"{more}}}]}}"#);
        let sum = r#","digest":"sha256:AB""#;
        let list = format!("[{},{},{},{},{}]",
            a("v2.4.19", "WizLab.dmg", sum), a("rust-v0.4.0", &asset("0.4.0", "macos"), sum), a("rust-v0.10.0", &asset("0.10.0", "macos"), sum),
            a("rust-v0.11.0", &asset("0.11.0", "macos"), ""), a("rust-v0.12.0", &asset("0.12.0", "windows"), sum));
        let u = newest(list.as_bytes(), "0.3.0", "macos").unwrap().unwrap();
        assert_eq!((u.version.as_str(), u.sha256.as_str(), u.bytes), ("0.10.0", "ab", 5));
        assert_eq!(newest(list.as_bytes(), "0.3.0", "windows").unwrap().unwrap().version, "0.12.0");
        assert_eq!(newest(list.as_bytes(), "0.10.0", "macos").unwrap(), None);
        assert!(newest(b"{}", "0.3.0", "macos").is_err());
    }

    #[test]
    fn a_changed_file_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a");
        std::fs::write(&p, "abc").unwrap();
        let sum = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(verify(&p, sum).is_ok());
        std::fs::write(&p, "abd").unwrap();
        assert!(verify(&p, sum).is_err());
    }
}
