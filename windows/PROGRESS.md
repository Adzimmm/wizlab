# WizLab for Windows — progress

Approved plan: /Users/adzim/.claude/plans/composed-giggling-orbit.md (Electron + TypeScript + React; phases 1.0 / 1.1 / 1.2).

## Phase 1 — WizLab Windows 1.0.0 (built 2026-11-18)
Installer: `de/outputs/WizLab Windows Setup 1.0.0.exe` (210 MB, SHA-256 11f0c695a846ad9e4590f15c8e76bf9a31d77b17376eea5fc0606ab1e3a35f09). Per-user NSIS installer (no admin), Start Menu + desktop shortcuts, uninstaller; installed size about 650 MB (Electron + ffmpeg/ffprobe + yt-dlp).

In the app: Overview (drop any file), Image Tools (Image Splitter, Video to GIF, Image Converter, Compress Images; Image Enhancer "Coming Soon" like the Mac), Media Downloader (Video MP4/MOV/MKV, Audio MP3/WAV, "Update download engine"), PDF Tools workspace (Merge & Organize, Compress with before/after, Convert to DOCX/ODT/RTF/TXT/HTML/MD/PNG/JPEG/WebP/TIFF, Images into PDF, Save a copy), History, Settings (Light/Dark/System, accents, output folder, suffix, defaults).

Not yet (later phases): Edit tab (Annotate, Insert, Edit Text, Palang IC, Redact), OCR, documents → PDF, autosave/recovery, password-protected PDFs, search in PDF.

## Commands (run on this Mac)
- Tests: `bash de/windows/scripts/test-windows.sh` — tsc, Vitest engines (12), Playwright UI run with screenshots (8 checks).
- Packaged check on this Mac: `npx electron-builder --mac dir --arm64 --config build/mac-test.yml`, then `WIZLAB_EXE=…/dist-mac/mac-arm64/WizLab.app/Contents/MacOS/WizLab node tests/ui/screens.mjs <shots>` (delete dist-mac afterwards).
- Installer: `bash de/windows/scripts/build-windows.sh` — builds, runs `scripts/verify-package.mjs` (18 checks), copies the Setup to de/outputs.
- npm always with `--cache /Users/adzim/Documents/Codex/2026-10-21/de/windows/.npm-cache` (~/.npm has root-owned folders).
- sharp's Windows binary is unpacked by hand into app/node_modules/@img/sharp-win32-x64 (from `npm pack @img/sharp-win32-x64@0.35.5`); re-add it after a fresh `npm install`.

## Decisions (mirror the Mac app)
- Image Tools hub = Splitter, Video to GIF, Image Converter, Compress Images, Image Enhancer (Coming Soon). Resize/Crop/Rotate/Flip are not in the Mac hub either.
- PDF Tools opens the workspace directly. The workspace document is pdf-lib bytes in the renderer (undo/redo ≤ 20 snapshots); pdf.js draws pages; the renderer is served from app://wizlab so pdf.js can fetch its CMaps, fonts and wasm.
- PDF compression in main: image XObjects (DCT, Flate 8-bit RGB/Gray with PNG predictors) re-encoded with sharp; masks, Indexed, CMYK, 16-bit and Decode arrays left alone; result kept only when smaller; page count verified.
- Images: sharp (JPEG/PNG/WebP/TIFF/GIF/AVIF/SVG) + magick-wasm x86 (HEIC, camera RAW, BMP, ICO, PSD, TGA, JPEG 2000). AVIF replaces HEIC output on Windows.
- Media Downloader: yt-dlp.exe CLI with the format rules of downloader.py 2.4.15; MOV/MKV container step in Node (copy when codecs fit, HEVC → hvc1, else H.264/AAC). Cancel kills the whole process tree (taskkill /T).
- Video to GIF: ffprobe (rotation aware) + ffmpeg palettegen/paletteuse; presets Small 320/10, Balanced 480/15, Smooth 720/24; ≤ 30 s.
- WizLab.exe icon/version are written by build/after-pack.cjs with resedit (no Wine). Installer unsigned → SmartScreen "More info → Run anyway".

## Next (phase 2 / 3)
Edit tab with Annotate (QuadPoints highlights, comments, shapes, draw, Ctrl+Shift shortcuts), autosave/recovery, documents → PDF, then Edit Text / Insert / OCR with PDFium (pypdfium2 5.15.2 win_amd64, build 8149) + PDFiumBridge.c compiled with zig, tesseract.js.

## Phase 2 — WizLab Windows 1.1.0 (built 2026-11-19)
Installer: de/outputs/WizLab Windows Setup 1.1.0.exe (218 MB, SHA-256 c258df39908d0a0d206dabb648865398ad98b198ead173aa7c32e66f9552f48e).
- Edit → Annotate (default when a PDF opens): highlight/underline/strikethrough (QuadPoints; area mark on scans), comment, rectangle, ellipse, arrow, draw, select/move/delete, colour grid picker, line width; shortcuts Ctrl+Alt+V/H/U/S/N/R/O/A/P. Code: app/src/renderer/src/views/pdf/{annots.ts,Annotate.tsx,ColorPicker.tsx}.
- Convert: OCR for scanned pages (tesseract.js in the renderer, eng+msa in public/tessdata); Into PDF: Word, RTF, text, web page, Markdown, ODT (engines/documents.ts → hidden print window → A4).
- Autosave/recovery like the Mac (last open workspace, flushed on close).
- Tests: Vitest 14/14; UI run all PASS on the source build and on the packaged Mac build; verify-package 18/18.
- build-windows.sh re-adds @img/sharp-win32-x64 (npm prunes it).

## Phase 3 (next)
Insert (Add Text, images, signature, Palang IC, Redact) and Edit Text with PDFium (pypdfium2 5.15.2 win_amd64, build 8149) + PDFiumBridge.c via zig; OCR edit of scanned text.

## Phase 3 plan (started 2026-11-19, target 1.2.0)
Order: Insert first (pdf-lib only), then Edit Text (PDFium). Keep the Edit tabs in Workspace.tsx: enable "Insert" and "Edit Text" buttons (now disabled) and give each its own sub-bar + right panel, like the Mac (PDFEditTab annotate/insert/editText).
1. Insert tab (new file app/src/renderer/src/views/pdf/Insert.tsx; reuse PageOverlay pattern from Annotate.tsx for coordinates: viewport.convertToPdfPoint):
   - Text box: click on page → inline <textarea> overlay → Enter/click outside commits real page text with pdf-lib drawText; font = embedded TTF (add @pdf-lib/fontkit; Windows fonts from C:\Windows\Fonts via new IPC fonts:list / fonts:read; Mac test falls back to /System/Library/Fonts/Supplemental/Arial.ttf). Text Styles panel: font family, size, colour (ColorGridPicker), bold/italic via font file, underline/strike (draw lines), alignment.
   - Image or signature: file → wiz.images.forPdf → drawImage at clicked/centre position, size fit 40% page width; "Draw signature" = existing Ink tool (Annotate pen) shown in Insert bar.
   - Palang IC: popover like Mac stampPanel (purpose, recipient, date, horizontal/vertical 0.1–0.9, angle −80…80, size 8–48, opacity 0.15–1, colour) → diagonal red text drawn on the selected pages (or all), preview in panel. Mac text format: check PDFWorkspace.swift stampPanel + PDFICStamp for exact wording.
   - Redact: user selects text with the text layer (like highlight) → confirm "Redact selected text?" → black boxes drawn, then every page rasterised (pdf.js 2x render → JPEG) into a new PDF (Mac: "All pages become images… Undo remains available").
2. Edit Text (PDFium): download pypdfium2 5.15.2 win_amd64 wheel (pdfium.dll, build 8149), brew install zig, compile utility-source/PDFiumBridge.c (+ LoadLibrary shim) to wizbridge.dll and a mac dylib for tests, call via koffi from main (re-add koffi dependency, asarUnpack it). Port PDFNativeEngine pick_line / settext_group / place / explode logic from PDFEditing.swift. Big — may become 1.3.0 if Insert ships first.
3. Each step: tsc, vitest, tests/ui/screens.mjs (add checks), then packaged Mac test (build/mac-test.yml + WIZLAB_EXE), then scripts/build-windows.sh.

## 1.2.0 built 2026-11-19 — Insert
Installer: de/outputs/WizLab Windows Setup 1.2.0.exe (218 MB, SHA-256 4631d603fb39e2a1b087520badd00d1e3e5560a0f367adbd95e36c04e80b71f0).
- Edit → Insert tab: text box (real PDF text, standard fonts: Arial/Helvetica, Times, Courier; bold/italic/underline/strike/alignment/colour; Western European letters only), image or signature picture, draw signature (ink), Palang IC (Mac defaults; all pages or selected), Redact (select text → black boxes → all pages rasterised; undo works).
- Files: views/pdf/{Insert.tsx, insertEngine.ts, insertState.ts}; overlay tools 'text' | 'image' | 'redact' in Annotate.tsx.
- Tests: UI run ALL PASS (source + packaged Mac build), verify-package 18/18.
Next = 1.3.0 Edit Text with PDFium (see Phase 3 plan step 2); also consider fontkit + Windows fonts for Unicode text boxes, and re-editing added text boxes.

## 1.3.0 Edit Text — built 2026-11-19
- vendor/win-x64/pdfium.dll (pypdfium2 5.15.2 win_amd64 wheel, sha256 checked, build 8149) and vendor/win-x64/wizbridge.dll built with `zig cc -target x86_64-windows-gnu -shared -O2 -Wl,--export-all-symbols` from native/wizbridge/PDFiumBridge.c (copy of utility-source/PDFiumBridge.c + _WIN32 shim: LoadLibraryW with UTF-8→wide path, GetProcAddress).
- Mac test copies: vendor/darwin/libpdfium.dylib + libwizbridge.dylib (xcrun clang -dynamiclib).
Next: re-add koffi (3.3.8, asarUnpack) and write app/src/main/engines/pdfium.ts binding wiz_pdf_init / wiz_pdf_pick_line / wiz_pdf_settext_group / wiz_pdf_place_group / wiz_pdf_explode (signatures in PDFiumBridge.c lines 196–300; Swift callers in utility-source/PDFEditing.swift PDFNativeEngine: pick, replaceText, flatten). Engine works on temp files: renderer sends bytes → main writes temp in.pdf → bridge writes out.pdf → bytes back → commit. Then Edit Text tab: click line → pick_line returns box/text/font → inline editor over the line → Enter → settext_group (keep the PDF's own font when it covers the letters, else place a standard-font patch) → verify page text changed.
Edit Text design (1.3.0):
- pick v[32] layout: 0 depth, 1–4 path, 5 type (1 text), 6–9 box l,b,r,t (page space), 10 effective size, 11 Tf, 12–15 RGBA, 16 render mode, 17 invisible, 18–23 matrix, 24 flags, 25 weight, 26 italic, 27 embedded, 28–29 image px, 30 own patch, 31 line run count; group[] = run indices in the container; text = UTF-16 line.
- wiz_pdf_pick_line(in,page,x,y,v,text,cap,font,fontCap,group,groupCap); if depth>0 first wiz_pdf_explode(in,out,page,depth,i0..i3,&newIndex) and pick again on the exploded file.
- wiz_pdf_settext_group(in,out,page,idx,count,first,text16,sizeFactor 1,setColor 0,r,g,b,a,box) → 1 ok, 2 font lacks letters, 3 unsupported, 0 fail. On 2/3: wiz_pdf_transform_group(in,out,page,idx,count,0,0,1,0,remove=1) then renderer adds the new text with pdf-lib (insertEngine addTextBox) at box (size = v[10], colour v[12..14]).
- main engines/pdfium.ts via koffi (temp files in os.tmpdir), IPC pdfium:pick / pdfium:replace; renderer Edit Text tab: click → pick → inline editor over the line box → Enter → replace → verify page text contains the new text.

### 1.3.0 result
Installer: de/outputs/WizLab Windows Setup 1.3.0.exe (221.6 MB, SHA-256 996757842bd5cf15f69ef9bb3042306ebca8a6ace4700b684d8e65ced1edc1cd).
- Edit tab "Edit Text" enabled: click a line → wiz.pdfium.pick → inline input over the line (LineEditor in Annotate.tsx) → Enter → pdfium.replace; when the PDF font lacks a letter the line is removed and rewritten with insertEngine.addTextBox (standard font, same size/colour/place). One undo step via model.applyBytes.
- koffi's Windows native module is a separate package (@koromix/koffi-win32-x64@3.3.8): build-windows.sh unpacks it like sharp-win32; electron-builder unpacks @koromix/**; verify-package checks it plus pdfium.dll / wizbridge.dll (22 checks).
- Verified on this Mac: tsc, vitest 15, full UI run (Edit Text pick/replace/undo) on source and packaged Mac build. NOT run on real Windows.
- Known limits: line edit keeps the old highlight geometry; text inside images/scans not editable; replacement text box uses standard fonts (Western European letters).
Next ideas: Text Styles for edited lines (font/size/colour/bold), Unicode fallback via Windows fonts + fontkit, OCR-scan text editing.

## 1.3.1 Text Styles for Edit Text — built 2026-11-19
Installer: de/outputs/WizLab Windows Setup 1.3.1.exe (221.6 MB, SHA-256 1767ddced4dae29121adcfadc2c72f4c9c6f25bfba0e89c6df3b93edb2bf6be4).
- Edit Text panel: Text Styles (font: Original / Arial / Times New Roman / Courier New, size, Bold, Italic, Underline, Strikethrough, colour), Apply / Cancel. Logic in views/pdf/editText.ts (startLine / applyLine / cancelLine); state lineText + lineStyle in insertState.
- Original font: size (matrix scale) and colour are changed by PDFium in the PDF's own font (replaceLine options size/color); underline/strike drawn with pdf-lib along the returned box.
- Other font, or Bold/Italic toggled from the font's own weight: line removed (rewrite) and written again with addTextBox in the nearest/selected standard font.
- Line is no longer applied on blur; a click on the page applies the open line; switching tab drops it.
- Verified on this Mac: tsc, vitest 16, full UI run (size 32 in Helvetica-Bold; rewrite in Times-Bold) on source and packaged build. Not run on real Windows.
- Not done: tracking (letter spacing).

## 1.3.2 ICNS in Image Converter — built 2026-12-01
Installer: de/outputs/WizLab Windows Setup 1.3.2.exe (221.6 MB, SHA-256 24d34edcd0adb7c5bdab33a58f2885f4c951172e8434656f0a22828a9c4b0e1b). Older installers removed (user: keep only the latest).
- New src/main/engines/icns.ts: reads .icns (largest PNG / JPEG 2000 entry via magick, old packed is32/il32/ih32/it32 + masks, ARGB ic04/ic05/icsb); writes .icns (icp4–ic14 PNG, 16–1024 px, image centred on a transparent square).
- images.ts: 'icns' readable everywhere images are opened; 'ICNS' added to converterFormats (main + renderer); renderer imageExtensions accepts .icns drops.
- Tests: engine (system AirDrop.icns, hand-made is32+s8mk, own output read back + macOS sips), UI round trip PNG→ICNS→PNG; source + packaged Mac build pass. Not run on real Windows.
