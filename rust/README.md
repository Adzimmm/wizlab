# WizLab Rust

Image, video, download and QR tools for macOS and Windows, arranged like WizLab for Mac and made of the glass of BeatAI. Written in Rust. It stands beside the Swift and Electron apps in this repository: its name, its settings folder and its app id are its own, so installing it replaces nothing. It has no PDF tools.

| | |
|---|---|
| Version | see `Cargo.toml` (one number for everything) |
| App id | `com.adzim.wizlab.rust` |
| Settings | the folder `WizLab Rust` in Application Support (Mac) or AppData\Roaming (Windows) |

## What it does
- **Recipes:** several steps in one go, kept under a name. Drop pictures on a recipe and it starts. A recipe can also watch a folder while WizLab is open.
- **Images:** convert, compress, fit under a size such as 500 KB, sizes for Instagram, TikTok, Shopee and YouTube, watermark with words or a logo, resize, crop, rotate and flip, split into slides, remove private data, rename many files.
- **Video:** GIF from a part of a video; cut, and compress under a size such as 16 MB.
- **Media Downloader:** many links at once, playlists, resolution, subtitles, only a part. It runs yt-dlp.
- **QR Code:** link, WiFi or WhatsApp, with a logo. Every code is read back before it is shown.

The originals are only read; every result is a new file, and a taken name gets a number. Nothing is uploaded. The only thing WizLab fetches by itself is the list of releases, once a day, and that can be turned off.

## Layout
- `engine/` is everything that works on files. It knows nothing of windows or screens, so another interface (Android) can use it as it is: give it a folder for its helper programs with `proc::own_tools()`.
- `app/` is the interface. `src/app.rs` holds the state and what every command does, `src/views.rs` (the window, Overview, Image Tools, History, Settings) and `src/tools.rs` (a page for each tool) draw it out of `src/parts.rs`, `src/work.rs` runs the engine on other threads, `src/gfx/` is the glass renderer from BeatAI (wgpu: Metal, DirectX 12, Vulkan), `src/main.rs` and `src/platform.rs` are the window on each system.
- `pack/` makes the installers and the icons.

## Build
```bash
cargo run --release -p wizlab        # start it
cargo test                           # engine and interface; needs ffmpeg and yt-dlp
pack/make_mac.sh                     # on a Mac: app, disk image, and the zip for updates
pack/make_windows.sh                 # on a Mac or Linux: the Windows installer
```
- Mac: Xcode command line tools and Rust. At runtime `brew install ffmpeg yt-dlp`.
- Windows installer: `brew install zig makensis` and `rustup target add x86_64-pc-windows-gnullvm`. ffmpeg and yt-dlp are fetched from their makers' releases, checked, and put into the installer.
- The icons come from `app/assets/flask.svg`: `cargo run -p wizlab-engine --example icons -- app/assets/flask.svg pack/icon`

To look at the interface without a window (also on Linux), write a script of commands and run `cargo run --features wizlab/drive -- --drive script.txt`; the commands are listed in `app/src/drive.rs`.

## Publish a new version
WizLab looks at the releases of this repository whose tag begins with `rust-v`, so the other apps' releases do not disturb it.
1. Raise `version` in `Cargo.toml`.
2. Run both pack scripts.
3. Make a release with the tag `rust-v<version>` and attach `WizLab-Rust-<version>.dmg`, `WizLab-Rust-<version>-mac-arm64.zip` and `WizLab-Rust-Setup-<version>.exe`. What is written in the release is shown to people before they update.

GitHub publishes the SHA-256 of each file; WizLab installs nothing that does not match it. The apps are not signed with a certificate: the first time, right-click → Open on a Mac, and More info → Run anyway on Windows.
