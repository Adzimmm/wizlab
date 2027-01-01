//! Pictures of posts and albums, and everything else that is no video. gallery-dl knows the sites; it runs as a program of its own.

use crate::files::{Policy, Res, stem};
use crate::proc::{HALTED, Halt, follow, paths, run, tool, yt_dlp};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn start(at: &Path, all: bool) -> Command {
    let mut c = yt_dlp(at);
    let cache = std::env::temp_dir().join("wizlab-gallery.sqlite3");
    c.env("PATH", paths()).args(["--config-ignore", "--no-input", "--no-colors", "--no-mtime", "-o", "output.mode=pipe", "-o", "output.stdout=utf-8", "-o", "timeout=25", "-o"]).arg(format!("cache.file={}", cache.display()));
    // one link is one post: everything of a person is never fetched by accident
    c.args(if all { ["--range", "1-500"] } else { ["--range", "1-60"] });
    if !all {
        c.args(["--post-range", "1"]);
    }
    c
}

/// What is shown of a post before it is downloaded: its text, and the address of its first picture.
pub fn peek(url: &str, halt: &Halt) -> Option<(String, String)> {
    let o = run(start(&tool("gallery-dl")?, false).args(["--range", "1", "-j", "--", url]), halt).ok()?;
    first(&serde_json::from_slice(&o).ok()?)
}
fn first(v: &Value) -> Option<(String, String)> {
    // 3 stands for a file: its address, and what is known about it
    let f = v.as_array()?.iter().find(|m| m[0] == 3)?;
    let text = ["title", "content", "description", "caption", "text"].iter().filter_map(|k| f[2][*k].as_str()).map(|t| t.split_whitespace().collect::<Vec<_>>().join(" ")).find(|t| !t.is_empty());
    let text = text.or_else(|| f[2]["filename"].as_str().map(String::from)).unwrap_or_default();
    Some((text.chars().take(200).collect(), f[1].as_str().unwrap_or("").into()))
}

/// Everything in a post, each file as the site has it. None when the site is not known, or there is no gallery-dl.
pub fn fetch(url: &str, all: bool, save: &Policy, halt: &Halt, mut saved: impl FnMut(&Path)) -> Option<Res<Vec<PathBuf>>> {
    let at = tool("gallery-dl")?;
    let stage = match tempfile::Builder::new().prefix(".wizlab-").tempdir_in(save.desk()) {
        Ok(d) => d,
        Err(e) => return Some(Err(format!("The output folder cannot be written to: {e}"))),
    };
    let plain = Policy { folder: save.folder.clone(), suffix: String::new() };
    let (mut done, mut wrong) = (vec![], None);
    let r = follow(start(&at, all).arg("-D").arg(stage.path()).args(["--", url]), halt, |l| {
        let f = Path::new(l.trim());
        // only what it put there itself
        if !f.starts_with(stage.path()) || !f.is_file() {
            return;
        }
        let ext = f.extension().map_or("bin".into(), |e| e.to_string_lossy().into_owned());
        match plain.take(f, &stem(f), &ext) {
            Ok(p) => {
                saved(&p);
                done.push(p);
            }
            Err(e) => wrong = Some(e),
        }
    });
    Some(match (r, wrong) {
        (Err(e), _) if e.halted => Err(HALTED.into()),
        (_, Some(e)) if done.is_empty() => Err(e),
        _ if !done.is_empty() => Ok(done),
        (Err(e), _) if e.text.contains("Unsupported URL") => return None,
        (Err(e), _) => Err(e.last()),
        _ => Err("No media found".into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_is_shown_first() {
        let v = json!([[2, {"title": "x"}], [3, "https://a.b/1.jpg", {"content": " Pagi \n di sawah ", "filename": "1"}], [3, "https://a.b/2.jpg", {}]]);
        assert_eq!(first(&v), Some(("Pagi di sawah".into(), "https://a.b/1.jpg".into())));
        assert_eq!(first(&json!([[3, "https://a.b/1.jpg", {"title": "", "filename": "1"}]])).unwrap().0, "1");
        assert_eq!(first(&json!([[-1, {"error": "AbortExtraction"}]])), None);
    }
}
