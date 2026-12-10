#!/bin/bash
set -euo pipefail
root='/Users/adzim/Documents/Codex/2026-10-21/de'
cd '/Users/adzim/Documents/Codex/2026-10-09/https-pinetools-com-split-image-https/work/utility-source'
xcrun clang -target arm64-apple-macos14 -c PDFiumBridge.c -o "$root/work/PDFiumBridge-edit-test.o"
xcrun swiftc -D TESTING -target arm64-apple-macos14 -module-cache-path "$root/work/module-cache" Utility.swift Splitter.swift RawConverter.swift Enhance.swift Compressor.swift StudioStyle.swift AppFeatures.swift PDFTools.swift PDFReader.swift PDFWorkspace.swift PDFRecovery.swift PDFComparison.swift PDFEditing.swift PDFTextMatch.swift "$root/work/PDFiumBridge-edit-test.o" ImageTools.swift ToolHub.swift GIFEngine.swift VideoGIF.swift "$root/work/PDFEditReview.swift" -o "$root/work/PDFEditReview"
"$root/work/PDFEditReview"
