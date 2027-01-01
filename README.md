# WizLab

PDF, image and media tools by Adzim, for macOS and Windows 11.

| | Version | Built with |
|---|---|---|
| **WizLab Mac** | 2.4.19 | Swift, SwiftUI, PDFKit, PDFium, AVFoundation |
| **WizLab Windows** | 1.3.2 | Electron, React, TypeScript, PDFium (koffi), sharp |
| **WizLab Rust** (new, Mac and Windows) | 0.3.0 | Rust, wgpu, winit; see [rust/README.md](rust/README.md) |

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
- `windows/app/` the Electron app (`npm install`, `npm run dev`).
- `windows/native/` the PDFium bridge built as `wizbridge.dll`.
- `windows/scripts/` Windows build and test scripts.
- `rust/` WizLab Rust: one program for Mac and Windows, without PDF tools, its engine apart from its interface.

The scripts use absolute paths from the author's Mac; adjust them before building elsewhere. Third-party binaries (PDFium, ffmpeg, yt-dlp, Real-ESRGAN) are not stored here.

## Notes
- The Windows installer is not code-signed: Windows SmartScreen shows "Windows protected your PC". Choose More info → Run anyway.
- The Mac app is not notarized: right-click → Open the first time.
