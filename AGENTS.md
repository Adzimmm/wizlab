# Guide for AI coding agents (ChatGPT / Codex and others)

Read this before changing anything in this repository. It is the handoff from the previous agent.

## What WizLab is
WizLab is a desktop toolbox by Adzim. It has PDF tools, image tools, Video to GIF and a Media Downloader. There are two apps, the one in Swift and a newer one in Rust:

| App | Folder | Version | Stack |
|---|---|---|---|
| WizLab Mac | `mac/` | 2.4.19 (CFBundleVersion 40) | Swift + SwiftUI, PDFKit, PDFium via `PDFiumBridge.c`, ImageIO, AVFoundation, Vision |
| WizLab (new) | `rust/` | 0.7.1 | Rust, one program for Mac, Windows and Android: wgpu + winit, the glass renderer of the owner's BeatAI, ffmpeg, yt-dlp and gallery-dl as helpers |

There was a third, the old WizLab Windows 1.3.2 (`windows/`, Electron). The owner had it removed on 1 January 2027. Its source is in the git history before that day.

The owner speaks Malay. Write UI text in English. Write messages to the owner in Malay.

## Rules from the owner (follow them)
1. **Never overwrite the user's files.** PDFs and images are always saved as a new copy, and the original is only read.
2. **Keep everything local.** User files are never uploaded to any service. No analytics and no telemetry.
3. **Never remove features, source or user data** unless the owner asks for it.
4. **Bump the version consistently on every release.**
   - Mac: `mac/scripts/install-wizlab.sh`, `package-ilytools.sh` (CFBundleShortVersionString and CFBundleVersion +1), `package-wizlab-dmg.sh` (release notes) and the `fastHelp` text in `mac/source/Utility.swift`.
   - Rust: `version` in `rust/Cargo.toml`, nothing else.
5. **Test before claiming something works.**
   - The Windows version of the Rust app is built on a Mac. Never say it was tested on Windows unless it was.
6. **Releases:** each `rust-v…` release holds the files made for that version, under the names the packaging scripts give them, or the updates do not find them. On 1 January 2027 the owner asked for the old release (Mac 2.4.19, Windows 1.3.2) to be removed.

## Repository layout
- `mac/source/`: all app sources.
  - `Utility.swift` is the app entry and sidebar.
  - `ToolHub.swift` and `ImageTools.swift` hold the tool pages.
  - `PDFWorkspace.swift`, `PDFEditing.swift`, `PDFTextMatch.swift` and `PDFiumBridge.c` are the PDF editor.
  - `GIFEngine.swift` and `VideoGIF.swift` are Video to GIF.
  - `RawConverter.swift` is the Image Converter.
  - `downloader.py` is the Media Downloader, which runs yt-dlp.
- `mac/scripts/`: build, install and package scripts.
  - The order is `build-wizlab.sh` → `install-wizlab.sh` → `package-wizlab-dmg.sh`.
  - The `test-*.sh` scripts compile the sources with `-D TESTING` together with a review program from `mac/tests/`.
- `rust/`: the new WizLab, shown to people as just "WizLab". Read `rust/README.md` first.
  - The owner wants no PDF tools in it. The layout and the tool icons are those of WizLab Mac (`mac/source/`); only the glass style comes from BeatAI.
  - `engine/` must stay free of anything about windows and screens, because the Android app uses it too.
  - `android/` builds the same program as `app/` as a library for Android; only `app/src/android.rs` and `pack/android/` are its own. A narrow window (under 700 points) gets the arrangement for phones.
  - The Android signing key is in `~/.wizlab` of whoever builds it. Never commit it. A phone takes an update only when the same key signed it.
  - It has its own app id, settings folder and release tags (`rust-v…`), apart from those of the Swift app. Its name is the same, though: on a Mac it takes the place of the Swift app.
- `sync-from-sources.sh`: copies the owner's working folders into this repo. It only works on the owner's Mac.

## Not in the repo (you must provide them to build)
The Mac build expects the following:
- PDFium at `de/work/pdfium-runtime/pypdfium2_raw/libpdfium.dylib`.
- Homebrew `ffmpeg` and `yt-dlp` at runtime.

Scripts use absolute paths from the owner's Mac (`/Users/adzim/...`). Make them relative if you need to build somewhere else.

## Build and test
**Mac app** (Xcode command line tools, Apple Silicon, macOS 14+):
```bash
bash mac/scripts/build-wizlab.sh
bash mac/scripts/test-image-hub.sh
```

**WizLab (new, in Rust):**
```bash
cd rust && cargo test               # engine and interface, without a window
pack/make_mac.sh                    # on a Mac: app, DMG and the zip for updates
pack/make_windows.sh                # Windows installer, on a Mac or Linux
pack/make_android.sh                # Android APK, on a Mac or Linux with the Android SDK and NDK
```

## Known pitfalls (learned the hard way)
- **Mac, video preview:** do not use SwiftUI `VideoPlayer`, which crashes on macOS 27. Use `AVPlayerView` through `NSViewRepresentable`, as in `VideoGIF.swift`.
- **Mac, phone videos:** they may start with an empty edit. Read `track.load(.segments)` and use only the non-empty segments for the start and end times.
- **Mac, MKV, WebM and AVI:** these go through ffmpeg to a temporary H.264 MP4 (`GIFEngine.prepare`). `canDecode` probes one frame first.
- **Mac, ICNS output:** ImageIO drops sizes unless both 72 and 144 dpi entries are written (`RawConverter.icns`).
- **Mac, screen capture:** ScreenCaptureKit fails with error -3811 on the owner's Mac. UI checks use offscreen snapshots, and the snapshots render video black.

## Ideas the owner may want next
These are only suggestions. Ask the owner before starting any of them.
- Make the scripts path-independent and add CI on macOS.
- Code-sign and notarize the Mac app.
- Add auto-update to the Swift app, for example with Sparkle.
