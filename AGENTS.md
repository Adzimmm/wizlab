# Guide for AI coding agents (ChatGPT / Codex and others)

Read this before changing anything in this repository. It is the handoff from the previous agent.

## What WizLab is
WizLab is a desktop toolbox by Adzim. It has PDF tools, image tools, Video to GIF and a Media Downloader. There are two separate apps that share features and design, and a third, newer one in Rust:

| App | Folder | Version | Stack |
|---|---|---|---|
| WizLab Mac | `mac/` | 2.4.19 (CFBundleVersion 40) | Swift + SwiftUI, PDFKit, PDFium via `PDFiumBridge.c`, ImageIO, AVFoundation, Vision |
| WizLab Windows | `windows/` | 1.3.2 | Electron 45 + electron-vite, React 19, TypeScript, sharp, magick-wasm, pdf-lib, pdf.js, PDFium via koffi, tesseract.js |
| WizLab Rust | `rust/` | 0.3.0 | Rust, one program for Mac and Windows: wgpu + winit, the glass renderer of the owner's BeatAI, ffmpeg and yt-dlp as helpers |

The owner speaks Malay. Write UI text in English. Write messages to the owner in Malay.

## Rules from the owner (follow them)
1. **Never overwrite the user's files.** PDFs and images are always saved as a new copy, and the original is only read.
2. **Keep everything local.** User files are never uploaded to any service. No analytics and no telemetry.
3. **Never remove features, source or user data** unless the owner asks for it.
4. **Bump the version consistently on every release.**
   - Mac: `mac/scripts/install-wizlab.sh`, `package-ilytools.sh` (CFBundleShortVersionString and CFBundleVersion +1), `package-wizlab-dmg.sh` (release notes) and the `fastHelp` text in `mac/source/Utility.swift`.
   - Windows: `windows/app/package.json`, plus a section in `windows/PROGRESS.md`.
   - Rust: `version` in `rust/Cargo.toml`, nothing else.
5. **Test before claiming something works.**
   - The Windows app is developed and tested on a Mac.
   - Never say it was tested on Windows. The owner tests the installer on a real Windows 11 PC.
6. **Releases:** only the latest Mac DMG and the latest Windows Setup exe are kept. Attach both to a GitHub Release.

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
- `windows/app/src/main/`: the Electron main process.
  - `engines/` holds pdf, pdfium (koffi FFI), images, icns, media (ffmpeg), downloader (yt-dlp) and documents.
  - `ipc.ts` defines the IPC.
- `windows/app/src/preload/`: the safe API exposed to the renderer. The renderer has no Node access.
- `windows/app/src/renderer/src/`: the React UI.
  - `views/` has one file per tool. `views/pdf/` is the PDF workspace (Annotate, Insert, Edit Text, OCR).
- `windows/native/wizbridge/PDFiumBridge.c`: the same bridge as the Mac one, with a Windows shim. It is built into `wizbridge.dll` with zig.
- `windows/app/tests/`: Vitest engine tests (`tests/engine`) and a Playwright-for-Electron UI run with screenshots (`tests/ui/screens.mjs`).
- `rust/`: WizLab Rust. Read `rust/README.md` first.
  - The owner wants no PDF tools in it. The layout and the tool icons are those of WizLab Mac (`mac/source/`); only the glass style comes from BeatAI.
  - `engine/` must stay free of anything about windows and screens, because it is meant for Android later.
  - It has its own app id, settings folder and release tags (`rust-v…`), so it never replaces the other two apps.
- `sync-from-sources.sh`: copies the owner's working folders into this repo. It only works on the owner's Mac.

## Not in the repo (you must provide them to build)
The repo does not include `windows/vendor/`. You need these files:
- **`windows/vendor/win-x64/`**
  - `pdfium.dll`: from the pypdfium2 5.15.2 win_amd64 wheel, PDFium build 8149.
  - `wizbridge.dll`
  - `ffmpeg.exe` and `ffprobe.exe`: gyan.dev essentials.
  - `yt-dlp.exe`
  - `licenses/`
- **`windows/vendor/darwin/`**: `libpdfium.dylib` and `libwizbridge.dylib`, for running the tests on a Mac.

The Mac build expects the following:
- PDFium at `de/work/pdfium-runtime/pypdfium2_raw/libpdfium.dylib`.
- Homebrew `ffmpeg` and `yt-dlp` at runtime.

Scripts use absolute paths from the owner's Mac (`/Users/adzim/...`). Make them relative if you need to build somewhere else.

## Build and test
**Windows app:**
```bash
cd windows/app && npm install
npm run dev                         # run the app
bash ../scripts/test-windows.sh     # tsc + vitest + Playwright UI screenshots
bash ../scripts/build-windows.sh    # NSIS installer (built on macOS, no Wine)
```
- `build-windows.sh` re-unpacks `@img/sharp-win32-x64` and `@koromix/koffi-win32-x64`, because npm skips other-platform packages.
- `verify-package.mjs` checks that the DLLs and `.node` files are present and are x64 PE files.

**Mac app** (Xcode command line tools, Apple Silicon, macOS 14+):
```bash
bash mac/scripts/build-wizlab.sh
bash mac/scripts/test-image-hub.sh
```

**WizLab Rust:**
```bash
cd rust && cargo test               # engine and interface, without a window
pack/make_mac.sh                    # on a Mac: app, DMG and the zip for updates
pack/make_windows.sh                # Windows installer, on a Mac or Linux
```

## Known pitfalls (learned the hard way)
- **Mac, video preview:** do not use SwiftUI `VideoPlayer`, which crashes on macOS 27. Use `AVPlayerView` through `NSViewRepresentable`, as in `VideoGIF.swift`.
- **Mac, phone videos:** they may start with an empty edit. Read `track.load(.segments)` and use only the non-empty segments for the start and end times.
- **Mac, MKV, WebM and AVI:** these go through ffmpeg to a temporary H.264 MP4 (`GIFEngine.prepare`). `canDecode` probes one frame first.
- **Mac, ICNS output:** ImageIO drops sizes unless both 72 and 144 dpi entries are written (`RawConverter.icns`).
- **Mac, screen capture:** ScreenCaptureKit fails with error -3811 on the owner's Mac. UI checks use offscreen snapshots, and the snapshots render video black.
- **Windows, Edit Text:**
  - Edit Text uses `wiz_pdf_settext_group` to keep the PDF's own font for size and colour changes.
  - A change of font, bold or italic removes the line and rewrites it as a text box.
- **Windows, ICNS:** `engines/icns.ts` reads PNG, JPEG 2000 and old packed entries, and writes icp4–ic14 PNGs.

## Ideas the owner may want next
These are only suggestions. Ask the owner before starting any of them.
- Make the scripts path-independent and add CI: GitHub Actions on macOS for `test-windows.sh`, and a Windows runner to smoke-test the installer.
- Code-sign and notarize: Windows SmartScreen warns about the installer, and the Mac app is not notarized.
- Add auto-update: for example electron-updater on Windows, and Sparkle on Mac.
- Close the feature gaps between the Mac and Windows apps. See the "Not yet" lines in `windows/PROGRESS.md`.
