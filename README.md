# WizLab

PDF, image and media tools by Adzim, for macOS, and a newer app for macOS and Windows.

| | Version | Built with |
|---|---|---|
| **WizLab Mac** | 2.4.19 | Swift, SwiftUI, PDFKit, PDFium, AVFoundation |
| **WizLab** (new, Mac, Windows and Android) | 0.7.1 | Rust, wgpu, winit; see [rust/README.md](rust/README.md) |

Installers are on the [Releases](../../releases) page.

## Features
- **PDF:** annotate, edit text in the PDF's own font, insert text, images and signatures, merge, organize, compress, convert, OCR.
- **Images:** splitter, converter (RAW, SVG, HEIC, ICNS…), compressor, AI enhancer, resize, crop, rotate.
- **Video to GIF:** MP4, MOV, MKV, WebM and AVI.
- **Media Downloader:** YouTube, TikTok, Facebook and Pinterest to MP4, MOV, MKV, MP3 or WAV.

## Layout
- `mac/source/` Swift sources, PDFium bridge and the downloader script.
- `mac/scripts/` build, install, package and test scripts.
- `mac/tests/` test and review programs.
- `rust/` the new WizLab: one program for Mac and Windows, without PDF tools, its engine apart from its interface.

The scripts use absolute paths from the author's Mac; adjust them before building elsewhere. Third-party binaries (PDFium, ffmpeg, yt-dlp, Real-ESRGAN) are not stored here.

## Notes
- The old Windows app (1.3.2) was set aside on 1 January 2027. Its installer stays on the Releases page, and its source is in the git history before that day.
- The Mac app is not notarized: right-click → Open the first time.
