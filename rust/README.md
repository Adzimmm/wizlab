# WizLab Rust 0.2.0

Desktop preview for Windows and macOS. The interface uses Rust with egui and eframe. The existing Swift and Electron apps remain separate.

## Start

On Windows, extract the preview ZIP and open WizLab.exe. The executable is unsigned. It requires Windows x64 and a working OpenGL driver. For a source build, install current stable Rust and the native build tools for your OS. From this directory run `cargo run --locked`.

Type a tool name, format or action on the launcher to search. Try `resize`, `merge` or `mp3`. Press Enter to open the first match. Press Esc to clear the query or return to the launcher. Ctrl+K (Cmd+K on Mac) focuses search. **History** lists exports from this session.

Use **Open files**, Ctrl+O (Cmd+O on Mac), or drag files onto the window. Select a single file type per batch. You can also pass paths on the command line. A new selection replaces the previous one. Use **Add more** to extend a batch. Outputs use the suffix `_WizLab` with a counter for duplicates. The app keeps export history in memory until you close it.

- **PDF tools** merge documents in list order, extract a page range, rotate all pages clockwise, compress streams or export selectable text. Use unlocked copies. Merging may discard outlines and interactive forms. Editing can invalidate signatures. Page extraction does not securely redact content.
- **Image tools** save PNG, JPEG, WebP, BMP or TIFF. Resize, rotate, split into vertical slices or combine into A4 PDF pages. Animated inputs use the first frame. JPEG and PDF flatten transparency onto white.
- **Video to GIF** produces a looping clip up to 30 seconds long. Install FFmpeg on PATH.
- **Downloader** uses yt-dlp, ffmpeg and ffprobe on PATH for supported public HTTPS links. Only use media you have permission to download. Online service support depends on the site and your installed tools. Some sites require additional runtimes. Neither media utility is bundled. On Mac the app also checks Homebrew's standard bin directories.

The PDF editor, annotation, OCR, recovery, full format coverage and settings from the original apps are still pending. Keep using the originals for those workflows.

## Build and verify

- Windows x64 with Visual Studio C++ Build Tools and Windows SDK installed, run `scripts\windows.cmd` in an x64 Native Tools command prompt.
- macOS with Xcode command line tools installed, run `bash scripts/mac.sh`. The script creates an ad hoc signed local app in the release directory. Distribution requires separate signing and notarization.
- The platform scripts use the icon files under assets. To regenerate the multi-size icons into a fresh folder run `cargo run --locked --example icons -- target/icons`.

Run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`. With FFmpeg, ffprobe and yt-dlp available run `cargo test --locked -- --include-ignored` for the offline media tests as well. The downloader test generates a local tone and enables local input only in the test process.

The preview was exercised on Linux. Cross-target checks do not validate a native Windows or Mac session. On each target, try a PNG to WebP export twice, check both copies and the unchanged source, merge two PDFs, inspect page order, then create a GIF from a local video.

The bundled Manrope typeface is licensed under the SIL Open Font License 1.1. See `assets/Manrope-OFL.txt`.
