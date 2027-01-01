//! Where results go. An original is only read, and nothing that exists is ever written over.

use std::io::Write;
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

pub type Res<T> = Result<T, String>;

/// Where finished files are put, and what is added to their names.
#[derive(Clone, Debug)]
pub struct Policy {
    pub folder: PathBuf,
    pub suffix: String,
}

impl Policy {
    /// Where unfinished work lies: beside the results, so that the last step is one rename. Android's shared folders are slow
    /// and know no links, so there it is a place of the app's own.
    pub fn desk(&self) -> PathBuf {
        if cfg!(target_os = "android") { std::env::temp_dir() } else { self.folder.clone() }
    }
    /// A file beside the place where the result will be, so that only a finished one takes its name.
    pub fn stage(&self) -> Res<NamedTempFile> {
        std::fs::create_dir_all(&self.folder).map_err(|e| format!("The output folder cannot be used: {e}"))?;
        tempfile::Builder::new().prefix(".wizlab-").tempfile_in(self.desk()).map_err(|e| format!("The output folder cannot be written to: {e}"))
    }
    pub fn save(&self, data: &[u8], stem: &str, ext: &str) -> Res<PathBuf> {
        let mut t = self.stage()?;
        t.write_all(data).map_err(|e| format!("The file could not be written: {e}"))?;
        self.publish(t, stem, ext)
    }
    /// Moves a finished file into the folder, or copies it when that is on another disk.
    pub fn take(&self, from: &Path, stem: &str, ext: &str) -> Res<PathBuf> {
        let t = self.stage()?;
        if std::fs::rename(from, t.path()).is_err() {
            std::fs::copy(from, t.path()).map_err(|e| format!("The file could not be saved: {e}"))?;
        }
        self.publish(t, stem, ext)
    }
    /// A copy of a file under another name.
    pub fn copy(&self, from: &Path, stem: &str, ext: &str) -> Res<PathBuf> {
        let t = self.stage()?;
        std::fs::copy(from, t.path()).map_err(|e| format!("The file could not be copied: {e}"))?;
        self.publish(t, stem, ext)
    }
    /// Gives a finished file its name; the next free number if that name is taken.
    #[cfg_attr(target_os = "android", allow(unused_mut))]
    pub fn publish(&self, mut t: NamedTempFile, stem: &str, ext: &str) -> Res<PathBuf> {
        t.flush().map_err(|e| e.to_string())?;
        // temporary files are private; a saved one is like any other
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(t.path(), std::fs::Permissions::from_mode(0o644));
        }
        let name = safe(&format!("{stem}{}", self.suffix));
        for n in 1..100_000 {
            let out = self.folder.join(if n == 1 { format!("{name}.{ext}") } else { format!("{name}_{n}.{ext}") });
            #[cfg(target_os = "android")]
            {
                let say = |e: std::io::Error| format!("The file could not be saved: {e}");
                match std::fs::OpenOptions::new().write(true).create_new(true).open(&out) {
                    Ok(mut f) => {
                        let r = std::fs::File::open(t.path()).and_then(|mut from| std::io::copy(&mut from, &mut f)).and_then(|_| f.sync_all());
                        if let Err(e) = r {
                            let _ = std::fs::remove_file(&out); // it was made here a moment ago
                            return Err(say(e));
                        }
                        return Ok(out);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    // a file from before WizLab was installed again is there, but cannot be seen
                    Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && n < 50 => continue,
                    Err(e) => return Err(say(e)),
                }
            }
            #[cfg(not(target_os = "android"))]
            match t.persist_noclobber(&out) {
                Ok(_) => return Ok(out),
                Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => t = e.file,
                Err(e) => return Err(format!("The file could not be saved: {}", e.error)),
            }
        }
        Err("There are too many copies. Choose another folder.".into())
    }
}

/// A name without the characters that folders are made of.
pub fn safe(s: &str) -> String {
    let s: String = s.chars().map(|c| if matches!(c, '/' | ':' | '\\' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '-' } else { c }).collect();
    let s = s.trim().trim_start_matches('.').to_string();
    if s.is_empty() { return "Untitled".into() }
    // most disks take 255 bytes for a name
    let end = (0..=s.len().min(200)).rev().find(|&i| s.is_char_boundary(i)).unwrap_or(0);
    s[..end].to_string()
}
pub fn stem(p: &Path) -> String {
    p.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}
pub fn name(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}
pub fn bytes(p: &Path) -> u64 {
    std::fs::metadata(p).map_or(0, |m| m.len())
}
pub fn size(b: u64) -> String {
    match b {
        0..1000 => format!("{b} bytes"),
        1000..1_000_000 => format!("{:.0} KB", b as f64 / 1e3),
        1_000_000..1_000_000_000 => format!("{:.1} MB", b as f64 / 1e6),
        _ => format!("{:.2} GB", b as f64 / 1e9),
    }
}

fn ext(p: &Path) -> String {
    p.extension().unwrap_or_default().to_string_lossy().to_lowercase()
}
/// Formats this program reads by itself, and after them the ones it leaves to macOS.
pub const OWN: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "ico", "tga", "qoi", "ppm", "pgm", "pbm", "svg"];
pub const SYSTEM: &[&str] = &["heic", "heif", "avif", "jp2", "icns", "psd", "exr", "dng", "cr2", "cr3", "crw", "nef", "nrw", "arw", "sr2", "srf", "raf", "orf", "rw2", "pef", "srw", "3fr", "iiq", "erf", "mrw", "raw"];
pub const VIDEOS: &[&str] = &["mp4", "mov", "m4v", "mkv", "webm", "avi", "mpg", "mpeg", "wmv", "flv", "3gp", "ts", "mts", "m2ts", "ogv"];
pub fn is_image(p: &Path) -> bool {
    let e = ext(p);
    OWN.contains(&e.as_str()) || SYSTEM.contains(&e.as_str())
}
pub fn is_video(p: &Path) -> bool {
    VIDEOS.contains(&ext(p).as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_written_over() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("gambar é.png");
        std::fs::write(&src, "original").unwrap();
        let p = Policy { folder: d.path().into(), suffix: String::new() };
        // even with no suffix, the original keeps its name
        let a = p.save(b"one", &stem(&src), "png").unwrap();
        let b = p.copy(&src, &stem(&src), "png").unwrap();
        let c = p.take(&a, "x/y:z", "png").unwrap();
        assert!(a != src && b != a && !a.exists());
        assert_eq!((name(&b), name(&c)), ("gambar é_3.png".into(), "x-y-z.png".into()));
        assert_eq!(std::fs::read_to_string(&src).unwrap(), "original");
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 3);
        assert_eq!(safe(&"é".repeat(300)).len(), 200);
    }
}
