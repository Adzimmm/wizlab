//! Keeps the downloader, yt-dlp, up to date by itself: sites change all the time, and an old one stops working.

use crate::files::Res;
use crate::proc::{Halt, run, tool, yt_dlp};
use crate::update::{self, Update};
use std::path::Path;
use std::process::Command;

const LATEST: &str = "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest";

fn number(v: &str) -> Option<Vec<u32>> {
    v.trim().split('.').map(|p| p.parse().ok()).collect::<Option<Vec<_>>>().filter(|v| v.len() >= 3)
}
pub fn version(p: &Path, halt: &Halt) -> Option<String> {
    let o = run(yt_dlp(p).args(["--ignore-config", "--version"]), halt).ok()?;
    Some(String::from_utf8_lossy(&o).trim().to_string()).filter(|v| number(v).is_some())
}

/// The newest release that has this file and a checksum for it.
fn newest(list: &[u8], file: &str) -> Option<Update> {
    let r: serde_json::Value = serde_json::from_slice(list).ok()?;
    let version = r["tag_name"].as_str().filter(|v| number(v).is_some())?;
    let a = r["assets"].as_array()?.iter().find(|a| a["name"] == file)?;
    let url = a["browser_download_url"].as_str().filter(|u| u.starts_with("https://github.com/yt-dlp/yt-dlp/releases/download/"))?;
    let sum = a["digest"].as_str()?.strip_prefix("sha256:")?;
    Some(Update { version: version.into(), notes: String::new(), url: url.into(), sha256: sum.to_lowercase(), bytes: a["size"].as_u64().unwrap_or(0) })
}

/// Brings yt-dlp up to date, and fetches it when it is not there. `home` is a folder that belongs to WizLab and is one of
/// `proc::own_tools()`; what others installed, such as Homebrew, is left alone. Gives the version when there is a new one.
pub fn renew(home: &Path, halt: &Halt) -> Res<Option<String>> {
    if cfg!(windows) {
        // the program that came with WizLab lies in a folder of this person and can replace itself
        let p = crate::proc::need("yt-dlp")?;
        let old = version(&p, halt);
        run(Command::new(&p).args(["--ignore-config", "-U"]), halt).map_err(|e| e.last())?;
        return Ok(version(&p, halt).filter(|v| Some(v) != old.as_ref()));
    }
    let phone = cfg!(target_os = "android");
    if phone {
        crate::proc::need("python")?; // the app is still being unpacked
    }
    let u = newest(&update::read(LATEST, halt)?, if phone { "yt-dlp" } else { "yt-dlp_macos.zip" }).ok_or("The list of versions could not be read.")?;
    let old = tool("yt-dlp").and_then(|p| version(&p, halt));
    if old.as_deref().and_then(number) >= number(&u.version) {
        return Ok(None);
    }
    std::fs::create_dir_all(home).map_err(|e| e.to_string())?;
    let d = tempfile::Builder::new().prefix(".new-").tempdir_in(home).map_err(|e| e.to_string())?;
    let zip = update::fetch(&u, d.path(), halt)?;
    if phone {
        // one file; it has to start here before it takes the place of the one that works
        if version(&zip, halt).and_then(|v| number(&v)) != number(&u.version) {
            return Err("The new downloader does not start on this phone.".into());
        }
        std::fs::rename(&zip, home.join("yt-dlp")).map_err(|e| format!("The downloader could not be put in place: {e}"))?;
        return Ok(Some(u.version));
    }
    let new = d.path().join("new");
    run(Command::new("/usr/bin/ditto").args(["-x", "-k"]).arg(&zip).arg(&new), halt).map_err(|e| e.last())?;
    // it has to start here before it takes the place of the one that works
    if version(&new.join("yt-dlp_macos"), halt).and_then(|v| number(&v)) != number(&u.version) {
        return Err("The new downloader does not start on this Mac.".into());
    }
    put(home, &new, &u.version)?;
    Ok(Some(u.version))
}

/// Puts the unpacked folder into its place and lets the name `yt-dlp` point at it. A download that goes on keeps the one it has.
#[cfg(unix)]
fn put(home: &Path, new: &Path, version: &str) -> Res<()> {
    let say = |e: std::io::Error| format!("The downloader could not be put in place: {e}");
    let (to, link) = (home.join(format!("yt-dlp-{version}")), home.join("yt-dlp"));
    let before: Option<std::path::PathBuf> = std::fs::read_link(&link).ok().and_then(|l| Some(home.join(l.parent()?)));
    if to.exists() {
        std::fs::remove_dir_all(&to).map_err(say)?;
    }
    std::fs::rename(new, &to).map_err(say)?;
    let next = home.join(".yt-dlp-next");
    let _ = std::fs::remove_file(&next);
    std::os::unix::fs::symlink(Path::new(&format!("yt-dlp-{version}")).join("yt-dlp_macos"), &next).map_err(say)?;
    std::fs::rename(&next, &link).map_err(say)?;
    for e in std::fs::read_dir(home).into_iter().flatten().flatten() {
        let p = e.path();
        if e.file_name().to_string_lossy().starts_with("yt-dlp-") && p != to && Some(&p) != before.as_ref() {
            let _ = std::fs::remove_dir_all(&p);
        }
    }
    Ok(())
}
#[cfg(not(unix))]
fn put(_home: &Path, _new: &Path, _version: &str) -> Res<()> {
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn the_newest_downloader() {
        let l = |tag: &str, more: &str| format!(r#"{{"tag_name":"{tag}","assets":[{{"name":"yt-dlp_macos.zip","size":5,"browser_download_url":"https://github.com/yt-dlp/yt-dlp/releases/download/{tag}/yt-dlp_macos.zip"{more}}}]}}"#);
        let u = newest(l("2026.12.12", r#","digest":"sha256:AB""#).as_bytes(), "yt-dlp_macos.zip").unwrap();
        assert_eq!((u.version.as_str(), u.sha256.as_str()), ("2026.12.12", "ab"));
        assert!(newest(l("2026.12.12", "").as_bytes(), "yt-dlp_macos.zip").is_none() && newest(l("../x", r#","digest":"sha256:AB""#).as_bytes(), "yt-dlp_macos.zip").is_none());
        assert!(number("2026.10.26") < number("2026.12.12") && number("2026.12.12") < number("2026.12.12.1") && number("2026.9.1") < number("2026.10.1") && None < number("2026.1.1"));
    }

    #[test]
    fn the_new_one_takes_its_place() {
        let d = tempfile::tempdir().unwrap();
        for v in ["2026.1.1", "2026.2.1", "2026.3.1"] {
            let new = d.path().join("new");
            std::fs::create_dir(&new).unwrap();
            std::fs::write(new.join("yt-dlp_macos"), v).unwrap();
            put(d.path(), &new, v).unwrap();
            assert_eq!(std::fs::read_to_string(d.path().join("yt-dlp")).unwrap(), v);
        }
        // the one before stays for what is still running
        assert!(!d.path().join("yt-dlp-2026.1.1").exists() && d.path().join("yt-dlp-2026.2.1").exists());
    }
}
