#!/bin/bash
set -euo pipefail
cd '/Users/adzim/Documents/Codex/2026-10-21/de'
stage="$(mktemp -d '/private/tmp/WizLab-dmg.XXXXXX')"
trap 'rm -rf "$stage"' EXIT
ditto 'work/WizLab.app' "$stage/WizLab.app"
ln -s /Applications "$stage/Applications"
cat > "$stage/Read Me.txt" <<'EOF'
WizLab 2.4.19 by Adzim
For Apple Silicon Macs running macOS 14 or later.

INSTALL
Drag WizLab into Applications. Replace an older WizLab if prompted.

NEW IN 2.4.19
- Video to GIF opens MKV, WebM, AVI and other videos macOS cannot play (for example MKV files from Media Downloader). WizLab first makes a temporary MP4 with ffmpeg (the one Media Downloader uses); the original file is only read.

NEW IN 2.4.18
- Fixed: Video to GIF failed with "Cannot Open" for phone videos whose picture starts a moment after the sound (common on iPhone and Android, e.g. 4K HEVC). Frames are now taken only where the video has a picture, and one unreadable frame no longer stops the GIF.

NEW IN 2.4.17
- Fixed: WizLab closed when a video was added to Video to GIF on macOS 27. The video preview now uses the standard Mac player.

NEW IN 2.4.16
- Image Converter reads Mac icons (.icns) and Windows icons (.ico): the largest picture inside is used, so they convert to PNG, JPEG and the rest instead of being skipped as multi-page files.
- Image Converter can save ICNS: a full Mac icon from any picture, centred on a transparent square, from 16 to 1024 pixels (with Retina sizes).

NEW IN 2.4.15
- Media Downloader: the Video card has a format dropdown (MP4, MOV or MKV) and the Audio card has one too (MP3 or WAV). The choice is remembered.
- MP4 plays everywhere; MOV copies H.264/HEVC + AAC into QuickTime's format without re-encoding (other codecs are converted to H.264/AAC); MKV keeps the highest-quality streams in any codec; WAV is uncompressed audio for editing.

NEW IN 2.4.14
- Smoother: page thumbnails are made once per change and reused, so scrolling, selecting and switching tools no longer redraw every page.
- Calm animations: tools and tabs switch with a short fade, side panels slide in, the bottom bar eases in, tool buttons highlight smoothly, the OCR progress message fades in and out, and the text editor fades in. Reduce Motion turns them off.

NEW IN 2.4.13
- Merge & Organize is one tool: add PDFs (button, Add PDF tile or drag and drop) and their pages join the grid; drag pages into order, rotate, delete, split, and save.
- Save is at the bottom centre of every tool (Edit, Merge & Organize, Compress); Convert has its Convert button there. ⇧⌘S still saves a copy; the original file is never overwritten.
- Compress has its own panel on the right: Smallest, Balanced, High or Custom; image quality, resolution and largest image side; the size before and after updates by itself.
- Convert has its own panel: PDF to Word (.docx), OpenDocument (.odt), Rich Text, plain text, web page, Markdown, and PNG, JPEG, HEIC or TIFF images (scanned pages read with OCR); Word, RTF, text or web documents and images into PDF.

NEW IN 2.4.12
- Edit Text picks whole lines also when the letters sit inside form XObjects (as in PDFs saved by macOS, Canva and Figma); before, one letter was picked.
- Fixed: editing text inside a form could remove the form's other text. Forms are now opened up onto the page first (same look and place, checked against the page text), and nothing inside a form is removed directly.
- Word spacing of picked lines follows the PDF's own reading.

NEW IN 2.4.11
- Edit Text picks whole lines in PDFs that store every letter or word as its own text object (common in Canva and Figma exports): one click opens the full sentence, and Enter replaces it as one line, in the PDF's own font when it has the letters.
- Runs in another font or colour on the same line (a bold word, a link) stay separate, so their style is kept.
- Dashed outlines show one box per line instead of one per letter.
- Moving, resizing or deleting such a line moves the whole line.

NEW IN 2.4.10
- Annotate shortcuts (work from any tab and open Annotate): Select ⌃⌘V, Highlight ⌃⌘H, Underline mark ⌃⌘U, Strikethrough mark ⌃⌘S, Comment ⌃⌘N, Rectangle ⌃⌘R, Ellipse ⌃⌘O, Arrow ⌃⌘A, Draw ⌃⌘P. Delete removes the selected mark.
- Tool tooltips show their shortcut, and the shortcut list (⌘/) has an Annotate section.
- Highlight ⌃⌘H also marks text that is already selected.

NEW IN 2.4.9
- A PDF opens in Annotate. Annotate is only for marking up: Select, Highlight, Comment, Rectangle, Ellipse, Arrow and Draw (the Shapes tab is part of Annotate now). Text editing stays in Edit Text.
- Highlight works like a highlighter: drag across text and it is marked on the text (with QuadPoints, so other PDF readers show it too). On scanned pages without text, drag over the area. Underline and strikethrough marks are options of the Highlight tool.
- Highlights are no longer boxes that move: Select picks a highlight to recolour or delete it, without moving it. Shapes, drawings and comments can still be dragged.
- Comments open empty and selected; type the comment in the panel.
- Annotate panel: mark colours, colour and line width for comments, shapes and drawings, comment text, Delete.
- Redact and Copy page text (OCR) moved to Edit Text.

NEW IN 2.4.8
- Dashed outlines, the text editor and the OCR progress message stay inside the PDF area when you zoom or scroll.
- Underline and Strikethrough in Text Styles now style the text you edit or add (drawn under/through the line, in PDF text, local-font text and text inside images).
- Add Text writes real PDF text: click the page, type, Enter. Click it later to edit it (text highlighted), restyle it, or drag the move handle to place it. Older text boxes can be edited in place with a double-click and removed with Delete.
- Pictures inside scans and images (photos, logos, QR codes) are found with orange outlines: drag to move, drag a corner to resize, Delete to remove, or Replace… in the panel. The space a picture leaves is filled with the background around it.
- Separate image objects in PDFs can be dragged and resized the same way.
- Cleaner style names for variable fonts (for example "Bold · Display").

NEW IN 2.4.7
- PDF text keeps its own font: the typed letters are written with the PDF's embedded font, size, spacing and colour, so the line looks the same. If that font lacks a typed letter, the same font installed on this Mac (or the closest one) is used, and the status line says which.
- Text inside images and scans: pages are read with OCR in the background with a progress message, recognised lines get purple outlines, and the font, weight, size, spacing, colour and alignment are detected from the pixels. On commit the old letters are removed from the image itself (no white box) and the new text is drawn into the same pixels, with invisible real text for search and copy.
- Every font installed on this Mac in the Text Styles panel: searchable font list, style (weight) menu and character spacing.
- Custom colour picker: palette grid, greys, opacity, Hex or RGB entry, and saved colours.
- Text an earlier version drew over an image is removed when you click it, and the original line is read again.
- Clicking an empty area while editing text no longer shows a "No text was found" alert.
- Original PDF text is edited in place: click a text line, type over it, Enter commits, Escape cancels.
- Fixed "Text verification failed" when edited lines kept a trailing or double space.
- New editor layout: Annotate, Shapes, Insert and Edit Text tabs, page thumbnails, floating page and zoom bar, Text Styles panel and Save changes.
- Dashed outlines show every editable text and image object, including text inside form XObjects.
- Five-tool PDF workspace: Edit, Merge, Organize, Compress and Convert.
- Single toolbar, filename tab, adjacent thumbnails toggle and bottom zoom slider.
- PDF-scoped shortcuts and a shortcut reference popover.
- Local PDFium content editing: text blocks (also inside form XObjects) and image objects.
- PDF annotations, text formatting, comments, shapes, drawing/signature and image insertion.
- Palang IC preview, purpose/recipient/date, position, angle, opacity and optional flattening.
- Redaction rasterizes all pages in a new copy, removing selectable text and annotations.
- Original text editing does not reflow paragraphs; grouped objects are unsupported.
- PDFium and dependency license notices are included in the application Resources folder.

PREVIOUSLY ADDED
- Permanent icon sidebar with name tooltips, PDF tools across the top and Focus Mode.
- Synchronized before/after PDF compression comparison.
- Named PDF groups from page ranges.
- Local workspace autosave with recovery on restart.

ALSO INCLUDED
- PDF workspace with Read/Organize views, page thumbnails, search and zoom.
- Merge, split selected pages, compression preview, PDF/image conversion.
- Page reorder, rotate, remove, and Undo/Redo before Save As.
- Image Splitter restored in Image Tools, including selected-image handoff.

ALSO INCLUDED
- Video to GIF in Image Tools: trim up to 30 seconds, choose size and frame rate, preview and save.
- Small, Balanced and Smooth presets, loop controls, animated preview and exact output size.
- GIF History with saved settings and collision-safe output when overwrite is disabled.
- Refreshed workspace, tool cards, drop areas, Light/Dark themes and persistent action bars.

Image, PDF and GIF processing happens locally on your Mac.
Media Downloader needs internet access.

This personal release is ad-hoc signed and is not Apple-notarized.
If macOS blocks a trusted copy, its Open Anyway option is in System Settings > Privacy & Security.
EOF
hdiutil create -volname 'WizLab 2.4.19' -srcfolder "$stage" -ov -format UDZO 'outputs/WizLab Mac 2.4.19.dmg'
hdiutil verify 'outputs/WizLab Mac 2.4.19.dmg'
