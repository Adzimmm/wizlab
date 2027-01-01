//! Videos: looked at, cut, made smaller and turned into GIFs, with ffmpeg.

use crate::files::*;
use crate::proc::{Halt, follow, need, run};
use image::RgbaImage;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug, PartialEq)]
pub struct Video {
    pub path: PathBuf,
    pub secs: f64,
    pub w: u32,
    pub h: u32,
    pub sound: bool,
}

pub fn inspect(p: &Path, halt: &Halt) -> Res<Video> {
    let out = run(
        Command::new(need("ffprobe")?).args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height,duration,sample_aspect_ratio:stream_side_data=rotation:stream_tags=rotate:format=duration", "-of", "json", "-protocol_whitelist", "file"]).arg(p),
        halt,
    )
    .map_err(|e| if e.halted { e.text } else { "This video could not be read. It may be damaged.".into() })?;
    let v: serde_json::Value = serde_json::from_slice(&out).map_err(|_| "This video could not be read.")?;
    let s = &v["streams"][0];
    let n = |v: &serde_json::Value| v.as_f64().or_else(|| v.as_str()?.parse().ok());
    let (w, h) = (n(&s["width"]).unwrap_or(0.0), n(&s["height"]).unwrap_or(0.0));
    let secs = n(&v["format"]["duration"]).or_else(|| n(&s["duration"])).unwrap_or(0.0);
    if w < 1.0 || h < 1.0 || !secs.is_finite() || secs < 0.1 {
        return Err("This file has no video that can be read.".into());
    }
    // pixels that are not square
    let wide = s["sample_aspect_ratio"].as_str().and_then(|r| r.split_once(':')).and_then(|(a, b)| Some(a.parse::<f64>().ok()? / b.parse::<f64>().ok()?)).filter(|r| r.is_finite() && *r > 0.0).unwrap_or(1.0);
    let turn = s["side_data_list"].as_array().and_then(|a| a.iter().find_map(|d| n(&d["rotation"]))).or_else(|| n(&s["tags"]["rotate"])).unwrap_or(0.0);
    let (w, h) = ((w * wide).round() as u32, h as u32);
    let (w, h) = if (turn as i64).rem_euclid(180) == 90 { (h, w) } else { (w, h) };
    let sound = run(Command::new(need("ffprobe")?).args(["-v", "error", "-select_streams", "a", "-show_entries", "stream=index", "-of", "csv=p=0", "-protocol_whitelist", "file"]).arg(p), halt).is_ok_and(|o| !o.is_empty());
    Ok(Video { path: p.into(), secs, w, h, sound })
}

/// One picture out of a video, at most `edge` pixels on its longest side.
pub fn still(v: &Video, at: f64, edge: u32, halt: &Halt) -> Res<RgbaImage> {
    let k = (edge as f64 / v.w.max(v.h) as f64).min(1.0);
    let (w, h) = (((v.w as f64 * k).round() as u32).max(1), ((v.h as f64 * k).round() as u32).max(1));
    // the last moments of a file often hold no picture, so an earlier one is taken
    for back in [0.0, 0.25, 1.0] {
        let px = run(
            Command::new(need("ffmpeg")?).args(["-nostdin", "-v", "error", "-protocol_whitelist", "file", "-ss", &format!("{:.3}", (at - back).max(0.0)), "-i"]).arg(&v.path).args([
                "-map", "0:v:0", "-frames:v", "1", "-vf", &format!("scale={w}:{h}"), "-pix_fmt", "rgba", "-f", "rawvideo", "-",
            ]),
            halt,
        );
        match px {
            Ok(px) if px.len() == (w * h * 4) as usize => return RgbaImage::from_raw(w, h, px).ok_or_else(|| "No picture.".into()),
            Err(e) if e.halted => return Err(e.text),
            _ => {}
        }
    }
    Err("No picture could be read there.".into())
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct GifPlan {
    pub from: f64,
    pub to: f64,
    pub edge: u32,
    pub fps: u32,
    pub forever: bool,
}
pub const LONGEST: f64 = 30.0;

/// Makes the GIF as a file that disappears unless somebody keeps it.
pub fn gif(v: &Video, g: &GifPlan, halt: &Halt) -> Res<Vec<u8>> {
    let len = g.to - g.from;
    if !(0.05..=LONGEST + 0.01).contains(&len) || g.from < 0.0 {
        return Err("Choose a part between 0.1 and 30 seconds.".into());
    }
    let out = tempfile::Builder::new().suffix(".gif").tempfile().map_err(|e| e.to_string())?;
    let k = (g.edge as f64 / v.w.max(v.h) as f64).min(1.0);
    let (w, h) = (((v.w as f64 * k).round() as u32).max(1), ((v.h as f64 * k).round() as u32).max(1));
    let f = format!("[0:v:0]fps={},scale={w}:{h}:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=sierra2_4a:diff_mode=rectangle", g.fps);
    run(
        Command::new(need("ffmpeg")?)
            .args(["-nostdin", "-v", "error", "-protocol_whitelist", "file", "-ss", &format!("{:.3}", g.from), "-t", &format!("{len:.3}"), "-i"])
            .arg(&v.path)
            .args(["-filter_complex", &f, "-loop", if g.forever { "0" } else { "-1" }, "-f", "gif", "-y"])
            .arg(out.path()),
        halt,
    )
    .map_err(|e| if e.halted { e.text } else { format!("The GIF could not be made: {}", e.last()) })?;
    let data = std::fs::read(out.path()).map_err(|e| e.to_string())?;
    if data.len() < 20 { Err("There is no picture in that part. Try another one.".into()) } else { Ok(data) }
}

/* ───────── smaller videos ───────── */

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shrink {
    pub from: f64,
    pub to: f64,
    /// longest edge, 0 to keep the size
    pub edge: u32,
    /// the largest file, in bytes; 0 to go by quality
    pub most: u64,
    /// 0..1, when there is no limit
    pub quality: f32,
    pub sound: bool,
}

fn even(v: f64) -> u32 {
    (((v / 2.0).round() * 2.0) as u32).max(2)
}

/// Writes an MP4 that plays everywhere. `tell` hears how far it is, 0..1.
pub fn shrink(v: &Video, s: &Shrink, to: &Path, halt: &Halt, mut tell: impl FnMut(f32)) -> Res<()> {
    let len = s.to - s.from;
    if len < 0.05 || s.from < 0.0 {
        return Err("Choose a longer part.".into());
    }
    let sound = s.sound && v.sound;
    let big = v.w.max(v.h) as f64;
    let size = |edge: f64| { let k = (edge / big).min(1.0); (even(v.w as f64 * k), even(v.h as f64 * k)) };
    let edge = if s.edge == 0 { big } else { s.edge as f64 };
    if s.most == 0 {
        let crf = (34.0 - 16.0 * s.quality.clamp(0.0, 1.0)).round();
        return encode(v, s, size(edge), &["-crf", &crf.to_string()], sound.then_some(128), to, halt, |t| tell(t));
    }
    // what may be spent on every second, with a little left for the container
    let all = s.most as f64 * 8.0 * 0.97 / len / 1000.0;
    let audio = if !sound { 0 } else if all > 900.0 { 128 } else if all > 300.0 { 64 } else { 32 };
    let mut kbps = all - audio as f64;
    if kbps < 24.0 {
        return Err(format!("{len:.0} seconds do not fit in {}. Cut a shorter part or allow a larger file.", crate::files::size(s.most)));
    }
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let log = dir.path().join("pass").to_string_lossy().into_owned();
    for _ in 0..4 {
        // fewer pixels look better than many that are starved
        let (mut e, r) = (edge.min(big), v.w.min(v.h) as f64 / big);
        while e > 320.0 && kbps * 1000.0 / (e * e * r * 30.0) < 0.035 {
            e *= 0.85;
        }
        let rate = format!("{kbps:.0}k");
        let pass = |n: &'static str| ["-b:v".to_string(), rate.clone(), "-pass".into(), n.into(), "-passlogfile".into(), log.clone()];
        let one = pass("1");
        encode(v, s, size(e), &one.each_ref().map(|s| s.as_str()), None, to, halt, |t| tell(t * 0.4))?;
        let two = pass("2");
        encode(v, s, size(e), &two.each_ref().map(|s| s.as_str()), sound.then_some(audio), to, halt, |t| tell(0.4 + t * 0.6))?;
        let got = bytes(to);
        if got <= s.most {
            return Ok(());
        }
        kbps *= (s.most as f64 / got as f64) * 0.94;
    }
    Err(format!("This video does not fit in {}. Cut a shorter part.", crate::files::size(s.most)))
}

#[allow(clippy::too_many_arguments)]
fn encode(v: &Video, s: &Shrink, (w, h): (u32, u32), how: &[&str], audio: Option<u32>, to: &Path, halt: &Halt, mut tell: impl FnMut(f32)) -> Res<()> {
    let len = s.to - s.from;
    let mut c = Command::new(need("ffmpeg")?);
    c.args(["-nostdin", "-v", "error", "-progress", "pipe:1", "-protocol_whitelist", "file", "-ss", &format!("{:.3}", s.from), "-t", &format!("{len:.3}"), "-i"]).arg(&v.path);
    c.args(["-map", "0:v:0", "-sn", "-dn", "-map_metadata", "-1", "-vf", &format!("scale={w}:{h}:flags=lanczos,setsar=1,format=yuv420p"), "-c:v", "libx264", "-preset", "fast"]).args(how);
    match audio {
        Some(k) => c.args(["-map", "0:a:0?", "-c:a", "aac", "-ac", if k < 64 { "1" } else { "2" }, "-b:a", &format!("{k}k")]),
        None => c.arg("-an"),
    };
    c.args(["-movflags", "+faststart", "-f", "mp4", "-y"]).arg(to);
    follow(&mut c, halt, |l| {
        if let Some(us) = l.strip_prefix("out_time_us=").and_then(|t| t.parse::<f64>().ok()) {
            tell((us / 1e6 / len).clamp(0.0, 1.0) as f32);
        }
    })
    .map_err(|e| if e.halted { e.text } else { format!("The video could not be written: {}", e.last()) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering::Relaxed;

    fn clip(dir: &Path, name: &str, secs: u32) -> PathBuf {
        let p = dir.join(name);
        let ok = Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", &format!("testsrc2=size=320x180:rate=25:duration={secs}"), "-f", "lavfi", "-i", &format!("sine=duration={secs}")]).arg(&p).status().unwrap();
        assert!(ok.success());
        p
    }

    #[test]
    fn a_video_becomes_a_gif() {
        use image::AnimationDecoder;
        let d = tempfile::tempdir().unwrap();
        let halt = Halt::default();
        for name in ["a.mp4", "b.mkv", "c.avi"] {
            let v = inspect(&clip(d.path(), name, 3), &halt).unwrap();
            assert_eq!((v.w, v.h, v.sound), (320, 180, true));
            assert_eq!(still(&v, 2.99, 100, &halt).unwrap().width(), 100);
            let g = gif(&v, &GifPlan { from: 1.0, to: 2.0, edge: 160, fps: 10, forever: true }, &halt).unwrap();
            let f = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(g)).unwrap().into_frames().collect_frames().unwrap();
            assert_eq!((f.len(), f[0].buffer().dimensions()), (10, (160, 90)));
        }
        halt.store(true, Relaxed);
        let v = Video { path: d.path().join("a.mp4"), secs: 3.0, w: 320, h: 180, sound: true };
        assert_eq!(still(&v, 0.0, 100, &halt).unwrap_err(), crate::proc::HALTED);
    }

    #[test]
    fn a_video_is_cut_and_fits() {
        let d = tempfile::tempdir().unwrap();
        let halt = Halt::default();
        let v = inspect(&clip(d.path(), "a.mp4", 8), &halt).unwrap();
        let out = d.path().join("o.mp4");
        let base = Shrink { from: 1.0, to: 6.0, edge: 0, most: 0, quality: 0.6, sound: true };
        let mut last = 0.0;
        shrink(&v, &base, &out, &halt, |t| last = t).unwrap();
        let o = inspect(&out, &halt).unwrap();
        assert!((o.secs - 5.0).abs() < 0.15 && o.sound && last > 0.9, "{o:?} {last}");
        for most in [60_000, 200_000] {
            shrink(&v, &Shrink { most, ..base }, &out, &halt, |_| {}).unwrap();
            assert!(bytes(&out) <= most, "{} > {most}", bytes(&out));
        }
        shrink(&v, &Shrink { edge: 160, sound: false, ..base }, &out, &halt, |_| {}).unwrap();
        let o = inspect(&out, &halt).unwrap();
        assert_eq!((o.w, o.h, o.sound), (160, 90, false));
        assert!(shrink(&v, &Shrink { most: 2_000, ..base }, &out, &halt, |_| {}).unwrap_err().contains("do not fit"));
    }
}
