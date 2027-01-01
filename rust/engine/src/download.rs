//! Downloads, with yt-dlp. It knows well over a thousand sites and looks for a video in the page of every other one.

use crate::files::*;
use crate::proc::{yt_dlp, Halt, follow, need, paths, run};
use crate::threads;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Kind {
    Mp4,
    Mov,
    Mkv,
    Mp3,
    Wav,
}
impl Kind {
    pub const ALL: [Kind; 5] = [Kind::Mp4, Kind::Mov, Kind::Mkv, Kind::Mp3, Kind::Wav];
    pub fn name(self) -> &'static str {
        match self { Kind::Mp4 => "MP4", Kind::Mov => "MOV", Kind::Mkv => "MKV", Kind::Mp3 => "MP3", Kind::Wav => "WAV" }
    }
    pub fn about(self) -> &'static str {
        match self { Kind::Mp4 => "Plays everywhere", Kind::Mov => "For QuickTime and Final Cut", Kind::Mkv => "Highest quality, any codec", Kind::Mp3 => "Small file, 192 kbps", Kind::Wav => "Uncompressed, for editing" }
    }
    pub fn sound(self) -> bool {
        matches!(self, Kind::Mp3 | Kind::Wav)
    }
    fn ext(self) -> String {
        self.name().to_lowercase()
    }
}

/// How every link of a batch is fetched.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct How {
    pub kind: Kind,
    /// most lines of picture: 1080, 720…; 0 for the best there is
    pub lines: u32,
    /// languages of subtitles, as `ms,en`; empty for none
    pub subs: String,
    /// every video of a playlist, not only the first
    pub playlist: bool,
    /// only this part, in seconds
    pub part: Option<(f64, f64)>,
}
impl Default for How {
    fn default() -> How {
        How { kind: Kind::Mp4, lines: 0, subs: String::new(), playlist: false, part: None }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Title(String),
    /// 0..1 of the file that is coming now
    Progress(f32),
    /// which one of a playlist, and of how many
    Place(u32, u32),
    Busy(&'static str),
    Saved(PathBuf),
    /// it went on, but not everything worked
    Note(String),
}

/// The links in whatever was pasted: apps often copy a sentence around them.
pub fn links(s: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for w in s.split(|c: char| c.is_whitespace() || "<>\"“”|".contains(c)) {
        // two links stuck together are two links
        let mut rest = w;
        while !rest.is_empty() {
            let from = rest.find("https://").into_iter().chain(rest.find("http://")).min();
            let (one, more) = match from {
                Some(i) => {
                    let t = &rest[i..];
                    // a link can carry another one inside (?url=https://…); only one without a mark before it is new
                    let next = t[8..].match_indices("http").map(|(j, _)| j + 8).find(|&j| (t[j..].starts_with("https://") || t[j..].starts_with("http://")) && !t[..j].ends_with(['=', '/', ':']));
                    (&t[..next.unwrap_or(t.len())], next.map_or("", |j| &t[j..]))
                }
                None => (rest, ""),
            };
            if let Some(l) = link(one, from.is_some()) && !out.contains(&l) {
                out.push(l);
            }
            rest = more;
        }
    }
    out
}
fn link(s: &str, whole: bool) -> Option<String> {
    let s = s.trim_end_matches(['.', ',', ')', ';', '!']);
    // typed without the beginning: only with a path, or a word like “ready.Go” would count
    let url = if whole { s.to_string() } else if s.contains('/') && !s.contains("://") { format!("https://{s}") } else { return None };
    let host = url.split_once("://")?.1.split(['/', '?', '#']).next()?;
    let end = host.rsplit('.').next()?.split(':').next()?;
    (host.contains('.') && !host.contains('@') && !host.starts_with('.') && (end.len() > 1 && !end.bytes().all(|b| b.is_ascii_digit()) || whole && host.split(':').next()?.parse::<std::net::Ipv4Addr>().is_ok()) && host.chars().next()?.is_alphanumeric()).then_some(url)
}

/// `1:02:03`, `4:30` or `90` as seconds.
pub fn clock(s: &str) -> Option<f64> {
    let p: Vec<&str> = s.trim().split(':').collect();
    if p.len() > 3 {
        return None;
    }
    p.iter().try_fold(0.0, |t, v| v.trim().parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0).map(|v| t * 60.0 + v))
}

/// What a link leads to, before it is downloaded.
pub struct Peek {
    pub title: String,
    /// how long it is, as `3:25`; empty when nobody says
    pub long: String,
    pub still: Option<image::DynamicImage>,
}
pub fn peek(url: &str, halt: &Halt) -> Res<Peek> {
    let (title, still, long) = if threads::is(url) {
        let p = threads::open(url, halt).map_err(|e| sorry(&e))?;
        (p.title, p.still.unwrap_or_default(), String::new())
    } else {
        let o = run(yt_dlp(&need("yt-dlp")?).env("PATH", paths()).args(["--ignore-config", "--no-warnings", "--color", "never", "--no-playlist", "--playlist-items", "1", "--skip-download", "--socket-timeout", "20", "--print", "%(title)s\n%(thumbnail|)s\n%(duration_string|)s", "--", url]), halt).map_err(|e| sorry(&e.last()))?;
        let o = String::from_utf8_lossy(&o).into_owned();
        let mut l = o.lines().map(|l| l.trim().to_string());
        let (title, still, long) = (l.next().unwrap_or_default(), l.next().unwrap_or_default(), l.next().unwrap_or_default());
        // less than a minute comes as bare seconds
        (title, still, if long.len() < 3 && !long.is_empty() { format!("0:{long:0>2}") } else { long })
    };
    Ok(Peek { title, long, still: picture(&still, halt) })
}
fn picture(url: &str, halt: &Halt) -> Option<image::DynamicImage> {
    if !url.starts_with("https://") {
        return None;
    }
    #[cfg(target_os = "android")]
    let d = {
        let mut d = vec![];
        crate::net::get(url, "Mozilla/5.0", &[], 30, 15_000_000, halt, &mut d).ok()?;
        d
    };
    #[cfg(not(target_os = "android"))]
    let d = {
        let curl = if cfg!(target_os = "macos") { "/usr/bin/curl" } else { "curl" };
        run(Command::new(curl).args(["-fsSL", "--proto", "=https", "--proto-redir", "=https", "--max-redirs", "5", "--connect-timeout", "15", "--max-time", "30", "--max-filesize", "15000000", "-A", "Mozilla/5.0", "--", url]), halt).ok()?
    };
    Some(crate::images::shrink(image::load_from_memory(&d).ok()?, 360))
}

pub fn fetch(url: &str, h: &How, save: &Policy, halt: &Halt, mut tell: impl FnMut(News)) -> Res<Vec<PathBuf>> {
    if !threads::is(url) {
        return one(url, None, h, save, halt, &mut tell);
    }
    // yt-dlp does not know Threads, so the videos are looked up first
    let post = threads::open(url, halt).map_err(|e| sorry(&e))?;
    tell(News::Title(post.title.clone()));
    let n = if h.playlist { post.videos.len() } else { 1 };
    let (mut done, mut bad) = (vec![], None);
    for (i, v) in post.videos.iter().take(n).enumerate() {
        if n > 1 {
            tell(News::Place(i as u32 + 1, n as u32));
        }
        let name = named(&post.title, &if n > 1 { format!("{} {}", post.code, i + 1) } else { post.code.clone() });
        match one(v, Some(&name), h, save, halt, &mut tell) {
            Ok(f) => done.extend(f),
            Err(e) if e == crate::proc::HALTED => return Err(e),
            Err(e) => bad = Some(e),
        }
    }
    match bad {
        Some(e) if done.is_empty() => Err(e),
        Some(e) => {
            tell(News::Note(format!("Some could not be downloaded. {e}")));
            Ok(done)
        }
        None => Ok(done),
    }
}
/// A name like the ones yt-dlp gives: the title, not too long, and what the site calls it.
fn named(title: &str, id: &str) -> String {
    let t = safe(title);
    let end = (0..=t.len().min(80)).rev().find(|&i| t.is_char_boundary(i)).unwrap_or(0);
    format!("{} [{id}]", t[..end].trim_end())
}

fn one(url: &str, name: Option<&str>, h: &How, save: &Policy, halt: &Halt, tell: &mut impl FnMut(News)) -> Res<Vec<PathBuf>> {
    match once(url, name, h, save, halt, tell) {
        // a site that refuses its subtitles should not keep the video back
        Err((e, done)) if done.is_empty() && !h.subs.is_empty() && e.to_lowercase().contains("subtitle") => {
            tell(News::Note("The subtitles were not available.".into()));
            once(url, name, &How { subs: String::new(), ..h.clone() }, save, halt, tell).map_err(|e| sorry(&e.0))
        }
        // some videos of a playlist may be private; the others are there
        Err((e, done)) if !done.is_empty() && e != crate::proc::HALTED => {
            tell(News::Note(format!("Some could not be downloaded. {}", sorry(&e))));
            Ok(done)
        }
        Err((e, _)) => Err(sorry(&e)),
        Ok(v) => Ok(v),
    }
}

fn args(url: &str, name: Option<&str>, h: &How, stage: &Path, ffmpeg: &Path) -> Vec<String> {
    let mut a: Vec<String> = ["--ignore-config", "--newline", "--color", "never", "--no-simulate", "--progress", "--no-mtime", "--windows-filenames", "--socket-timeout", "25", "--retries", "3", "--fragment-retries", "3",
        "--progress-template", "download:@P %(progress.downloaded_bytes)s %(progress.total_bytes)s %(progress.total_bytes_estimate)s",
        "--print", "before_dl:@T %(playlist_index|0)s %(n_entries|0)s %(title)s", "--print", "after_move:@F %(filepath)s"].map(String::from).into();
    let mut add = |v: &[&str]| a.extend(v.iter().map(|s| s.to_string()));
    // a percent sign in a name must not be taken for a field
    add(&["-o", &name.map_or("%(title).80B [%(id)s].%(ext)s".into(), |n| format!("{}.%(ext)s", n.replace('%', "%%")))]);
    add(&["-P", &stage.to_string_lossy(), "--ffmpeg-location", &ffmpeg.parent().unwrap_or(ffmpeg).to_string_lossy()]);
    // without the choice of a playlist, one link is one video: a whole channel is never fetched by accident
    add(if h.playlist { &["--yes-playlist", "--ignore-errors"] } else { &["--no-playlist", "--playlist-items", "1"] });
    let l = if h.lines > 0 { format!("[height<={}]", h.lines) } else { String::new() };
    match h.kind {
        Kind::Mp3 => add(&["-f", "ba/b", "-x", "--audio-format", "mp3", "--audio-quality", "192K"]),
        Kind::Wav => add(&["-f", "ba/b", "-x", "--audio-format", "wav"]),
        Kind::Mkv => add(&["-f", &format!("bv*{l}+ba/b{l}/bv*+ba/b/bv*"), "--merge-output-format", "mkv"]),
        // codecs that every player knows come first
        _ => add(&["-f", &format!("bv*{l}[vcodec^=avc1]+ba[ext=m4a]/b{l}[ext=mp4]/bv*{l}+ba/b{l}/bv*+ba/b/bv*"), "--merge-output-format", "mp4/mkv"]),
    }
    if !h.subs.is_empty() && !h.kind.sound() {
        add(&["--write-subs", "--write-auto-subs", "--sub-langs", &h.subs, "--convert-subs", "srt"]);
    }
    if let Some((from, to)) = h.part {
        add(&["--download-sections", &format!("*{from}-{to}"), "--force-keyframes-at-cuts"]);
    }
    // YouTube asks a small puzzle in JavaScript; a phone has nothing of its own that solves it
    if cfg!(target_os = "android") && let Some(js) = crate::proc::tool("qjs") {
        add(&["--js-runtimes", &format!("quickjs:{}", js.display())]);
    }
    add(&["--", url]);
    a
}

fn once(url: &str, name: Option<&str>, h: &How, save: &Policy, halt: &Halt, tell: &mut impl FnMut(News)) -> Result<Vec<PathBuf>, (String, Vec<PathBuf>)> {
    let fail = |e: String| (e, vec![]);
    let (yt, ffmpeg) = (need("yt-dlp").map_err(fail)?, need("ffmpeg").map_err(fail)?);
    std::fs::create_dir_all(&save.folder).map_err(|e| fail(format!("The output folder cannot be used: {e}")))?;
    // finished files move into the folder; what was cancelled disappears with this one
    let stage = tempfile::Builder::new().prefix(".wizlab-").tempdir_in(save.desk()).map_err(|e| fail(format!("The output folder cannot be written to: {e}")))?;
    let (mut done, mut wrong) = (vec![], None);
    let r = follow(yt_dlp(&yt).env("PATH", paths()).args(args(url, name, h, stage.path(), &ffmpeg)), halt, |l| {
        if let Some(p) = l.strip_prefix("@P ") {
            let n: Vec<Option<f64>> = p.split(' ').map(|v| v.parse().ok()).collect();
            if let [Some(got), a, b] = n[..] && let Some(all) = a.or(b).filter(|a| *a > 0.0) {
                tell(News::Progress((got / all).clamp(0.0, 1.0) as f32));
            }
        } else if let Some(t) = l.strip_prefix("@T ") {
            let mut t = t.splitn(3, ' ');
            let (i, n) = (t.next().and_then(|v| v.parse().ok()).unwrap_or(0), t.next().and_then(|v| v.parse().ok()).unwrap_or(0));
            if h.playlist && n > 1 {
                tell(News::Place(i, n));
            }
            if name.is_none() {
                tell(News::Title(t.next().unwrap_or("").into()));
            }
        } else if let Some(f) = l.strip_prefix("@F ") {
            tell(News::Busy("Preparing the file…"));
            match finish(Path::new(f), h.kind, save, halt) {
                Ok(v) => {
                    for p in v {
                        tell(News::Saved(p.clone()));
                        done.push(p);
                    }
                }
                Err(e) => wrong = Some(e),
            }
        }
    });
    match (r, wrong) {
        (Ok(()), None) if !done.is_empty() => Ok(done),
        (Ok(()), None) => Err(fail("Unsupported URL".into())),
        (Err(e), _) => Err((if e.halted { e.text } else { e.text.lines().rev().find(|l| l.contains("ERROR")).map_or_else(|| e.last(), String::from) }, done)),
        (_, Some(e)) => Err((e, done)),
    }
}

// Codecs that QuickTime, Final Cut and phones open; anything else is made into H.264 and AAC.
const PLAIN_V: &[&str] = &["h264", "hevc", "prores", "mpeg4", "mjpeg"];
const PLAIN_A: &[&str] = &["aac", "alac", "mp3", "ac3", "eac3", "pcm_s16le", "pcm_s16be", "pcm_s24le", "pcm_s24be", "pcm_f32le"];

/// Puts a download into the container that was asked for, and moves it and its subtitles to their place.
fn finish(f: &Path, kind: Kind, save: &Policy, halt: &Halt) -> Res<Vec<PathBuf>> {
    let (dir, old) = (f.parent().unwrap_or(Path::new("")), stem(f));
    let want = kind.ext();
    let has = f.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let mut file = f.to_path_buf();
    if has != want {
        let out = dir.join(format!("{old}.out.{want}"));
        let say = |e: crate::proc::Wrong| if e.halted { e.text } else { format!("The file could not be prepared: {}", e.last()) };
        let codecs = |w: &str| -> Res<Vec<String>> {
            let o = run(Command::new(need("ffprobe")?).args(["-v", "error", "-select_streams", w, "-show_entries", "stream=codec_name", "-of", "csv=p=0"]).arg(f), halt).map_err(say)?;
            Ok(String::from_utf8_lossy(&o).lines().map(|l| l.trim_matches(',').trim().to_string()).collect())
        };
        let (v, a) = (codecs("V")?, codecs("a")?);
        let fits = kind == Kind::Mkv || v.iter().all(|c| PLAIN_V.contains(&c.as_str())) && a.iter().all(|c| PLAIN_A.contains(&c.as_str()));
        let base = || -> Res<Command> { let mut c = Command::new(need("ffmpeg")?); c.args(["-nostdin", "-v", "error", "-i"]).arg(f).args(["-map", "0:V:0?", "-map", "0:a:0?"]); Ok(c) };
        let mut copied = false;
        if fits {
            let mut c = base()?;
            c.args(["-c", "copy"]);
            if v.iter().any(|c| c == "hevc") && kind != Kind::Mkv {
                c.args(["-tag:v", "hvc1"]);
            }
            copied = match run(c.arg("-y").arg(&out), halt) { Ok(_) => true, Err(e) if e.halted => return Err(e.text), Err(_) => false };
        }
        if !copied {
            run(base()?.args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "18", "-vf", "crop=trunc(iw/2)*2:trunc(ih/2)*2", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "192k", "-y"]).arg(&out), halt).map_err(say)?;
        }
        file = out;
    }
    let plain = Policy { folder: save.folder.clone(), suffix: String::new() };
    // a bare file on a server has no title, so its name would stand there twice
    let once = old.strip_suffix(']').and_then(|o| o.split_once(" [")).filter(|(a, b)| a == b).map_or(old.as_str(), |o| o.0);
    let first = plain.take(&file, once, &want)?;
    let name = stem(&first);
    let mut all = vec![first];
    for e in std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if let Some(l) = n.strip_prefix(&format!("{old}.")).and_then(|r| r.strip_suffix(".srt")) {
            all.push(plain.take(&e.path(), &format!("{name}.{l}"), "srt")?);
        }
    }
    Ok(all)
}

/// Says what went wrong in plain words.
fn sorry(e: &str) -> String {
    let v = e.to_lowercase();
    let any = |w: &[&str]| w.iter().any(|w| v.contains(w));
    let s = if any(&["cancelled", "install it in", "is missing", "output folder", "could not be prepared"]) {
        return e.into();
    } else if any(&["drm"]) {
        "This video is protected (DRM) and cannot be downloaded."
    } else if any(&["unsupported url", "no video", "no formats found", "no media found"]) {
        "No video was found at this link. Open the page of the video itself and copy that link."
    } else if any(&["login", "log in", "sign in", "private", "cookies", "friends only", "members-only", "authentication"]) {
        "This video needs an account. Only public videos can be downloaded."
    } else if any(&["403", "429", "blocked", "captcha", "challenge", "not a bot"]) {
        "The site refused this download. Try again later, or update yt-dlp."
    } else if any(&["unavailable", "not available", "removed", "404", "not found", "suspended"]) {
        "This video is gone, or not shown in your country."
    } else if any(&["timed out", "resolve", "network", "connection", "proxy", "tunnel"]) {
        "The connection failed. Check your internet and try again."
    } else {
        return format!("It could not be downloaded: {}", e.trim_start_matches("ERROR: "));
    };
    s.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn links_out_of_anything() {
        assert_eq!(links("Tengok ni! https://vt.tiktok.com/ZS123/ best."), ["https://vt.tiktok.com/ZS123/"]);
        assert_eq!(links("http://example.com/a.mp4?x=1\nhttps://youtu.be/abc, vimeo.com/76979871 https://youtu.be/abc"), ["http://example.com/a.mp4?x=1", "https://youtu.be/abc", "https://vimeo.com/76979871"]);
        assert_eq!(links("https://a.com/1https://b.com/2"), ["https://a.com/1", "https://b.com/2"]);
        assert_eq!(links("https://a.com/?u=https://b.com/2"), ["https://a.com/?u=https://b.com/2"]);
        for bad in ["", "hello", "siap.Jom", "and/or", "3.50/kg", "file:///etc/hosts", "https://a@evil.com/x", "https://localhost/", "--exec x/y"] {
            assert!(links(bad).is_empty(), "{bad}");
        }
    }

    #[test]
    fn times() {
        assert_eq!((clock("90"), clock("4:30"), clock("1:02:03.5")), (Some(90.0), Some(270.0), Some(3723.5)));
        assert_eq!((clock("x"), clock(""), clock("1:2:3:4"), clock("-3")), (None, None, None, None));
    }

    #[test]
    fn what_yt_dlp_is_told() {
        let a = |h: How| args("https://x.com/1", None, &h, Path::new("/s"), Path::new("/b/ffmpeg")).join(" ");
        let s = a(How::default());
        assert!(s.contains("--no-playlist --playlist-items 1") && s.ends_with("-- https://x.com/1") && !s.contains("--write-subs"));
        let s = a(How { lines: 720, subs: "ms,en".into(), playlist: true, part: Some((5.0, 9.5)), ..Default::default() });
        for w in ["[height<=720]", "--yes-playlist", "--sub-langs ms,en", "--download-sections *5-9.5"] {
            assert!(s.contains(w), "{w}");
        }
        assert!(a(How { kind: Kind::Mp3, subs: "ms".into(), ..Default::default() }).contains("--audio-format mp3") );
    }

    #[test]
    fn names_of_posts() {
        assert_eq!(named("Jom 50% off / raya?", "AbC"), "Jom 50% off - raya- [AbC]");
        assert!(named(&"é".repeat(99), "x").len() <= 84);
        assert!(args("https://a.b/c.mp4", Some("50% off [x]"), &How::default(), Path::new("/s"), Path::new("/b/ffmpeg")).contains(&"50%% off [x].%(ext)s".to_string()));
    }

    /// Public posts that are really out there: `cargo test -- --ignored real_posts`. They may be deleted some day.
    #[test]
    #[ignore]
    fn real_posts() {
        let d = tempfile::tempdir().unwrap();
        let save = Policy { folder: d.path().into(), suffix: String::new() };
        let get = |u: &str, playlist| {
            let r = fetch(u, &How { playlist, ..Default::default() }, &save, &Halt::default(), |n| if matches!(n, News::Title(_) | News::Place(..)) { println!("  {n:?}") });
            println!("{u}: {:?}", r.as_ref().map(|v| v.iter().map(|p| { let i = crate::video::inspect(p, &Halt::default()).unwrap(); format!("{} {}×{} {:.1}s", crate::files::name(p), i.w, i.h, i.secs) }).collect::<Vec<_>>()));
            r
        };
        assert_eq!(get("https://www.threads.com/@nba/post/Dho73cOFkYy", false).unwrap().len(), 1);
        assert_eq!(get("https://www.threads.net/t/DhBo9uzkuuy", false).unwrap().len(), 1);
        assert_eq!(get("https://www.threads.com/@mosseri/post/Dg0aShEEuzX", true).unwrap().len(), 4);
        assert!(get("https://www.threads.com/@nba/post/DhpBD69ueI5", false).unwrap_err().contains("No video"));
        assert!(get("https://www.threads.com/@nba/post/DhpBD69uAAA", false).unwrap_err().contains("gone"));
        for u in ["https://www.threads.com/@nba/post/Dho73cOFkYy", "https://x.com/UltimaShadowX/status/1577719286659006464", "https://www.youtube.com/watch?v=jNQXAC9IVRw"] {
            let p = peek(u, &Halt::default()).unwrap();
            let i = p.still.unwrap();
            println!("{u}: “{}” {} {}×{}", p.title, p.long, i.width(), i.height());
        }
        assert_eq!(get("https://x.com/UltimaShadowX/status/1577719286659006464", false).unwrap().len(), 1);
    }

    /// Serves one file, as a web site would.
    fn site(body: Vec<u8>) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        let body = std::sync::Arc::new(body);
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let body = body.clone();
                std::thread::spawn(move || {
                    let mut b = [0; 4096];
                    let n = s.read(&mut b).unwrap_or(0);
                    let ask = String::from_utf8_lossy(&b[..n]).to_lowercase();
                    let from = ask.split_once("range: bytes=").and_then(|r| r.1.split('-').next()?.parse::<usize>().ok()).filter(|f| *f < body.len());
                    let (code, part) = match from {
                        _ if ask.contains("/none") => ("404 Not Found".to_string(), &b""[..]),
                        Some(f) => (format!("206 Partial Content\r\nContent-Range: bytes {f}-{}/{}", body.len() - 1, body.len()), &body[f..]),
                        None => ("200 OK\r\nAccept-Ranges: bytes".into(), &body[..]),
                    };
                    let _ = s.write_all(format!("HTTP/1.1 {code}\r\nContent-Type: video/mp4\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", part.len()).as_bytes());
                    let _ = s.write_all(part);
                });
            }
        });
        format!("http://{at}")
    }

    #[test]
    fn a_real_download() {
        // only this process: the test server is on this computer
        for k in ["NO_PROXY", "no_proxy"] {
            unsafe { std::env::set_var(k, "127.0.0.1") };
        }
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("s.mp4");
        assert!(Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", "testsrc2=size=160x90:rate=10:duration=4", "-f", "lavfi", "-i", "sine=duration=4"]).arg(&src).status().unwrap().success());
        let base = site(std::fs::read(&src).unwrap());
        let out = d.path().join("out");
        let save = Policy { folder: out.clone(), suffix: "_x".into() };
        let halt = Halt::default();
        let mut news = vec![];
        for kind in Kind::ALL {
            let f = fetch(&format!("{base}/klip.mp4"), &How { kind, ..Default::default() }, &save, &halt, |n| news.push(n)).unwrap();
            assert_eq!(f[0].extension().unwrap().to_string_lossy(), kind.ext());
            assert!(bytes(&f[0]) > 1000);
        }
        assert!(news.iter().any(|n| matches!(n, News::Progress(p) if *p == 1.0)) && news.iter().any(|n| matches!(n, News::Title(t) if t.contains("klip"))), "{news:?}");
        // again: a second copy, and the first one stays
        fetch(&format!("{base}/klip.mp4"), &How::default(), &save, &halt, |_| {}).unwrap();
        let part = fetch(&format!("{base}/klip.mp4"), &How { part: Some((1.0, 2.0)), ..Default::default() }, &save, &halt, |_| {}).unwrap();
        let v = crate::video::inspect(&part[0], &halt).unwrap();
        assert!((v.secs - 1.0).abs() < 0.3, "{}", v.secs);
        assert_eq!(std::fs::read_dir(&out).unwrap().count(), 7);
        let e = fetch(&format!("{base}/none"), &How::default(), &save, &halt, |_| {}).unwrap_err();
        assert!(e.contains("gone"), "{e}");
        assert_eq!(std::fs::read_dir(&out).unwrap().count(), 7);
    }
}
