# WizLab

Image, video, download and QR tools for macOS and Windows, arranged like WizLab for Mac and made of the glass of BeatAI. Written in Rust. It stands beside the Swift app in this repository: its settings folder and its app id are its own. It is called WizLab like the others, so on a Mac it takes the place of the Swift app in Applications, and on Windows its shortcuts take the place of those of the old Electron app, which stays installed. It has no PDF tools.

| | |
|---|---|
| Version | see `Cargo.toml` (one number for everything) |
| App id | `com.adzim.wizlab.rust` |
| Settings | the folder `WizLab Rust` in Application Support (Mac) or AppData\Roaming (Windows) |

## What it does
- **Images:** convert, compress, fit under a size such as 500 KB, sizes for Instagram, TikTok, Shopee and YouTube, watermark with words or a logo, resize, crop, rotate and flip, split into slides, remove private data, rename many files.
- **Video:** GIF from a part of a video; cut, and compress under a size such as 16 MB.
- **Media Downloader:** many links at once, each with its title and picture, playlists, resolution, subtitles, only a part. It runs yt-dlp, and reads Threads itself.
- **QR Maker:** link, WiFi or WhatsApp, with a logo. Every code is read back before it is shown.
- **Color Studio:** ColorStudio without its gradients. A color by its code, its name, a wheel, sliders or inks, with all its codes; tints, shades, tones and harmonies; contrast of a pair, adjusted until it can be read; colors and a palette from a picture; 2,240 names by family; and all of it as CSS, Tailwind or JSON.

The originals are only read; every result is a new file, and a taken name gets a number. Nothing is uploaded. The only things WizLab fetches by itself are the list of releases and, when there is a newer one, yt-dlp, once a day; that can be turned off.

## Layout
- `engine/` is everything that works on files. It knows nothing of windows or screens, so another interface (Android) can use it as it is: give it a folder for its helper programs with `proc::own_tools()`.
- `app/` is the interface. `src/app.rs` holds the state and what every command does, `src/views.rs` (the window, Overview, Image Tools, History, Settings) and `src/tools.rs` (a page for each tool) and `src/colors.rs` (Color Studio) draw it out of `src/parts.rs`, `src/work.rs` runs the engine on other threads, `src/gfx/` is the glass renderer from BeatAI (wgpu: Metal, DirectX 12, Vulkan), `src/main.rs` and `src/platform.rs` are the window on each system.
- `pack/` makes the installers and the icons.

## Build
```bash
cargo run --release -p wizlab        # start it
cargo test                           # engine and interface; needs ffmpeg and yt-dlp
pack/make_mac.sh                     # on a Mac: app, disk image, and the zip for updates
pack/make_windows.sh                 # on a Mac or Linux: the Windows installer
```
- Mac: Xcode command line tools and Rust. At runtime `brew install ffmpeg`; yt-dlp is fetched by WizLab itself into its settings folder.
- Windows installer: `brew install zig makensis` and `rustup target add x86_64-pc-windows-gnullvm`. ffmpeg and yt-dlp are fetched from their makers' releases, checked, and put into the installer.
- The icons come from `app/assets/flask.svg`: `cargo run -p wizlab-engine --example icons -- app/assets/flask.svg pack/icon`

To look at the interface without a window (also on Linux), write a script of commands and run `cargo run --features wizlab/drive -- --drive script.txt`; the commands are listed in `app/src/drive.rs`.

## Publish a new version
WizLab looks at the releases of this repository whose tag begins with `rust-v`, so the other apps' releases do not disturb it.
1. Raise `version` in `Cargo.toml`.
2. Run both pack scripts.
3. Make a release with the tag `rust-v<version>` and attach `WizLab-<version>.dmg`, `WizLab-<version>-mac-arm64.zip` and `WizLab-Setup-<version>.exe`. What is written in the release is shown to people before they update.

GitHub publishes the SHA-256 of each file; WizLab installs nothing that does not match it. The apps are not signed with a certificate: the first time, right-click → Open on a Mac, and More info → Run anyway on Windows.
