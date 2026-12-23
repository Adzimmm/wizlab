use crate::{
    Result,
    files::{publish, stem},
};
use std::{
    io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use tempfile::{NamedTempFile, tempdir_in};

fn tool(name: &str) -> Command {
    // Apps opened in Finder do not normally inherit the shell's Homebrew PATH.
    #[cfg(target_os = "macos")]
    {
        let mut cmd = Command::new(name);
        let search = std::env::var_os("PATH").unwrap_or_default();
        let paths = std::env::split_paths(&search).chain([
            PathBuf::from("/opt/homebrew/bin"),
            PathBuf::from("/usr/local/bin"),
        ]);
        if let Ok(path) = std::env::join_paths(paths) {
            cmd.env("PATH", path);
        }
        cmd
    }
    #[cfg(not(target_os = "macos"))]
    Command::new(name)
}

fn run(cmd: &mut Command, name: &str) -> Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let output = cmd
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Could not start {name}. Check your PATH. {e}"))?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "{name}: {}",
            message.lines().last().unwrap_or("Processing failed.")
        )
        .into());
    }
    Ok(())
}
pub fn gif(
    src: &Path,
    dir: &Path,
    start: u32,
    seconds: u32,
    width: u32,
    fps: u32,
) -> Result<PathBuf> {
    let mut out = NamedTempFile::new_in(dir)?;
    let filter = format!(
        "fps={fps},scale=min({width}\\,iw):-1:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse"
    );
    run(
        tool("ffmpeg")
            .args([
                "-nostdin",
                "-v",
                "error",
                "-protocol_whitelist",
                "file",
                "-ss",
                &start.to_string(),
                "-t",
                &seconds.to_string(),
                "-i",
            ])
            .arg(src)
            .args(["-filter_complex", &filter, "-loop", "0", "-f", "gif", "-y"])
            .arg(out.path()),
        "FFmpeg",
    )?;
    if out.as_file().metadata()?.len() < 20 {
        return Err("No frames. Check the start time.".into());
    }
    out.as_file_mut().sync_all()?;
    publish(out, dir, &stem(src), "gif")
}

fn supported(link: &str) -> bool {
    let Ok(url) = url::Url::parse(link) else {
        return false;
    };
    let Some(host) = url.domain() else {
        return false;
    };
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && [
            "youtube.com",
            "youtu.be",
            "facebook.com",
            "fb.watch",
            "tiktok.com",
            "pinterest.com",
            "pin.it",
        ]
        .iter()
        .any(|&domain| {
            host == domain || host.strip_suffix(domain).is_some_and(|s| s.ends_with('.'))
        })
}

pub fn download(link: &str, dir: &Path, format: &str) -> Result<PathBuf> {
    let link = link.trim();
    if !supported(link) {
        return Err("Paste an HTTPS link from a supported site.".into());
    }
    save_media(link, dir, format, tool("yt-dlp"))
}

fn save_media(link: &str, dir: &Path, format: &str, mut cmd: Command) -> Result<PathBuf> {
    let work = tempdir_in(dir)?;
    cmd.current_dir(work.path()).args([
        "--ignore-config",
        "--no-playlist",
        "--no-progress",
        "--no-overwrites",
        "--socket-timeout",
        "20",
        "-o",
        "media.%(ext)s",
    ]);
    match format {
        "mp3" | "wav" => cmd.args(["-x", "--audio-format", format]),
        _ => cmd.args(["--recode-video", format]),
    };
    run(cmd.args(["--", link]), "yt-dlp")?;
    let mut file = std::fs::File::open(work.path().join(format!("media.{format}")))?;
    let mut tmp = NamedTempFile::new_in(dir)?;
    io::copy(&mut file, &mut tmp)?;
    publish(tmp, dir, "Download", format)
}
#[test]
fn links() {
    assert!(supported("https://m.youtube.com/watch?v=1"));
    for link in [
        "https://evilyoutube.com",
        "http://youtu.be/x",
        "https://youtube.com@evil.org",
        "file:///etc/hosts",
    ] {
        assert!(!supported(link))
    }
}

#[test]
#[ignore = "requires FFmpeg and yt-dlp on PATH"]
fn offline_audio() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("tone.wav");
    run(
        tool("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=1",
            ])
            .arg(&input),
        "FFmpeg",
    )?;
    let link = url::Url::from_file_path(&input).unwrap();
    assert!(download(link.as_str(), dir.path(), "mp3").is_err());
    let mut cmd = tool("yt-dlp");
    cmd.arg("--enable-file-urls");
    let saved = save_media(link.as_str(), dir.path(), "mp3", cmd)?;
    let info = tool("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_name",
            "-of",
            "csv=p=0",
        ])
        .arg(saved)
        .output()?;
    assert!(info.status.success());
    assert_eq!(String::from_utf8(info.stdout)?.trim(), "mp3");
    Ok(())
}
