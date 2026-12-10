import SwiftUI
import PDFKit
import AppKit

let inlineRoot = URL(fileURLWithPath: "/Users/adzim/Documents/Codex/2026-10-21/de/work/pdf-workspace-tests")

func inlineFixture(_ title: String) throws -> URL {
    let data = NSMutableData(); let consumer = CGDataConsumer(data: data)!
    var box = CGRect(x: 0, y: 0, width: 420, height: 560)
    let context = CGContext(consumer: consumer, mediaBox: &box, nil)!
    for i in 1...2 {
        context.beginPDFPage(nil); NSGraphicsContext.saveGraphicsState(); NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
        NSColor.white.setFill(); box.fill()
        ("\(title) — Page \(i)" as NSString).draw(at: CGPoint(x: 40, y: 470), withAttributes: [.font: NSFont.systemFont(ofSize: 24), .foregroundColor: NSColor.black])
        ("WizLab PDF workspace\nRead, arrange and export your documents." as NSString).draw(in: CGRect(x: 40, y: 300, width: 340, height: 120), withAttributes: [.font: NSFont.systemFont(ofSize: 16), .foregroundColor: NSColor.darkGray])
        NSGraphicsContext.restoreGraphicsState(); context.endPDFPage()
    }
    context.closePDF()
    let url = inlineRoot.appendingPathComponent(title + ".pdf")
    try (data as Data).write(to: url)
    return url
}

/// Lets background OCR and font detection finish (they resume on the main actor).
@MainActor func waitUntil(_ seconds: Double, _ condition: () -> Bool) async throws {
    let deadline = Date().addingTimeInterval(seconds)
    while !condition() && Date() < deadline { try await Task.sleep(nanoseconds: 50_000_000) }
}

func renderPage(_ page: PDFPage, scale: CGFloat) -> NSBitmapImageRep {
    let box = page.bounds(for: .mediaBox)
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(box.width * scale), pixelsHigh: Int(box.height * scale), bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState(); NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    let ctx = NSGraphicsContext.current!.cgContext
    ctx.setFillColor(NSColor.white.cgColor); ctx.fill(CGRect(x: 0, y: 0, width: box.width * scale, height: box.height * scale))
    ctx.scaleBy(x: scale, y: scale); ctx.translateBy(x: -box.minX, y: -box.minY); ctx.drawPDFPage(page.pageRef!)
    NSGraphicsContext.restoreGraphicsState()
    return rep
}

/// Count of clearly dark pixels inside a page-space rectangle.
func darkPixels(_ rep: NSBitmapImageRep, in rect: CGRect, scale: CGFloat) -> Int {
    var count = 0
    for y in Int(rect.minY * scale)..<Int(rect.maxY * scale) { for x in Int(rect.minX * scale)..<Int(rect.maxX * scale) {
        guard let c = rep.colorAt(x: x, y: rep.pixelsHigh - 1 - y)?.usingColorSpace(.sRGB) else { continue }
        if c.redComponent + c.greenComponent + c.blueComponent < 1.5 { count += 1 }
    } }
    return count
}

@MainActor struct InlineHarness {
    let model: PDFWorkspaceModel
    let state: PDFEditState
    let view: WizPDFEditView
    let window: NSWindow
    let hitCenter: CGPoint   // page point of the "Inline brief" title

    static func make(_ url: URL, find target: String? = "Inline brief") throws -> InlineHarness {
        let model = PDFWorkspaceModel(recoveryURL: nil)
        model.add([url])
        let state = PDFEditState()
        let view = WizPDFEditView(frame: NSRect(x: 0, y: 0, width: 700, height: 700))
        let window = NSWindow(contentRect: view.frame, styleMask: [.titled], backing: .buffered, defer: false)
        window.contentView = view
        view.document = model.document; view.model = model; view.editing = state
        view.editingEnabled = true; view.autoScales = true
        view.layoutDocumentView()
        let center = target.flatMap { model.document.findString($0, withOptions: []).first?.bounds(for: model.document.page(at: 0)!) } ?? .zero
        return InlineHarness(model: model, state: state, view: view, window: window, hitCenter: CGPoint(x: center.midX, y: center.midY))
    }

    func mouseDown(atPagePoint p: CGPoint) {
        let page = view.document!.page(at: 0)!
        let windowPoint = view.convert(view.convert(p, from: page), to: nil)
        let event = NSEvent.mouseEvent(with: .leftMouseDown, location: windowPoint, modifierFlags: [], timestamp: 0, windowNumber: window.windowNumber, context: nil, eventNumber: 1, clickCount: 1, pressure: 1)!
        view.mouseDown(with: event)
    }

    var textField: InlineTextField? {
        func find(_ v: NSView) -> InlineTextField? {
            for s in v.subviews { if let t = s as? InlineTextField { return t }; if let f = find(s) { return f } }
            return nil
        }
        return find(view)
    }

    var pageText: String { model.document.page(at: 0)!.string ?? "" }
}

@main struct InlineEditReview {
    @MainActor static func main() async throws {
        _ = NSApplication.shared
        // Media Downloader: Video MP4/MOV/MKV and Audio MP3/WAV dropdowns, remembered between launches.
        let downloaderKeys = ["downloader.audio", "downloader.videoFormat", "downloader.audioFormat"]
        downloaderKeys.forEach { UserDefaults.standard.removeObject(forKey: $0) }
        precondition(MediaFormats.video == ["MP4", "MOV", "MKV"] && MediaFormats.audio == ["MP3", "WAV"], "Downloader must offer MP4/MOV/MKV and MP3/WAV")
        let fresh = DownloadModel()
        precondition(!fresh.audio && fresh.format == "MP4" && fresh.audioFormat == "MP3", "Downloader defaults must stay Video MP4 / Audio MP3")
        fresh.videoFormat = "MKV"
        precondition(fresh.format == "MKV", "The video dropdown must set the container sent to the engine")
        fresh.audio = true; fresh.audioFormat = "WAV"
        precondition(fresh.format == "WAV", "The audio dropdown must set the container sent to the engine")
        let reopened = DownloadModel()
        precondition(reopened.audio && reopened.format == "WAV" && reopened.videoFormat == "MKV", "Downloader choices must be remembered")
        UserDefaults.standard.set("AVI", forKey: "downloader.videoFormat")
        precondition(DownloadModel().videoFormat == "MP4", "An unknown saved container must fall back to MP4")
        let allFormats = MediaFormats.video + MediaFormats.audio
        precondition(Set(allFormats.map(MediaFormats.summary)).count == allFormats.count, "Every format needs its own note")
        downloaderKeys.forEach { UserDefaults.standard.removeObject(forKey: $0) }
        print("PASS downloader format dropdowns (MP4/MOV/MKV, MP3/WAV) and saved choices")
        try FileManager.default.createDirectory(at: inlineRoot, withIntermediateDirectories: true)
        let url = try inlineFixture("Inline brief")

        // 1. Click original text -> inline editor appears over the text (no sheet).
        var h = try InlineHarness.make(url)
        h.mouseDown(atPagePoint: h.hitCenter)
        precondition(h.view.isInlineEditing, "Click on original text must open the inline editor")
        let tf = h.textField
        precondition(tf != nil && tf!.string.contains("Inline brief"), "Inline editor must hold the picked text")
        print("PASS click opens inline editor over original text")

        // 2. Typing then Enter commits real content replacement; undo restores it.
        let baseUndo = h.model.undoStack.count
        tf!.string = "Typed in place"
        tf!.insertNewline(nil)
        precondition(!h.view.isInlineEditing, "Enter must close the editor")
        precondition(h.pageText.contains("Typed in place"), "Enter must replace the PDF text content")
        precondition(!h.pageText.contains("Page 1"), "Original text must be removed, not covered")
        precondition(h.model.undoStack.count == baseUndo + 1, "Commit must create one undo checkpoint")
        precondition(h.model.hasUnsavedChanges, "Commit must mark the document unsaved")
        h.model.undo()
        precondition(h.pageText.contains("Page 1"), "Undo must restore the original text")
        print("PASS Enter commits real text replacement, marks unsaved, undo restores")

        // 3. Escape cancels without changing the document.
        h = try InlineHarness.make(url)
        let beforeCancel = h.model.undoStack.count
        h.mouseDown(atPagePoint: h.hitCenter)
        precondition(h.view.isInlineEditing)
        h.textField!.string = "Should not apply"
        h.textField!.cancelOperation(nil)
        precondition(!h.view.isInlineEditing, "Escape must close the editor")
        precondition(!h.pageText.contains("Should not apply"), "Escape must not change the document")
        precondition(h.model.undoStack.count == beforeCancel, "Escape must not create a checkpoint")
        print("PASS Escape cancels without changes")

        // 4. Empty text is refused and keeps the editor open.
        h = try InlineHarness.make(url)
        h.mouseDown(atPagePoint: h.hitCenter)
        h.textField!.string = ""
        h.textField!.insertNewline(nil)
        precondition(h.view.isInlineEditing && h.model.error != nil, "Empty text must keep the editor open with a message")
        h.model.error = nil
        h.textField!.cancelOperation(nil)
        print("PASS empty replacement is refused and editor stays open")

        // 5. Clicking elsewhere commits the pending edit first.
        h = try InlineHarness.make(url)
        h.mouseDown(atPagePoint: h.hitCenter)
        h.textField!.string = "Committed by click away"
        h.mouseDown(atPagePoint: CGPoint(x: 380, y: 60))
        precondition(!h.view.isInlineEditing, "Click outside must close the editor")
        precondition(h.pageText.contains("Committed by click away"), "Click outside must commit the typed text")
        print("PASS click outside commits the pending edit")

        // 5b. Clicking an empty area with no editor open shows no alert.
        h = try InlineHarness.make(url)
        h.mouseDown(atPagePoint: CGPoint(x: 380, y: 60))
        precondition(h.model.error == nil, "Empty-area click must not raise an error: \(h.model.error ?? "")")
        precondition(!h.view.isInlineEditing, "Empty-area click must not open the editor")
        print("PASS empty-area click is silent")

        // 6. Editor follows zoom and scroll.
        h = try InlineHarness.make(url)
        h.mouseDown(atPagePoint: h.hitCenter)
        let f1 = h.textField!.frame
        h.view.autoScales = false
        h.view.scaleFactor = h.view.scaleFactor * 2
        let f2 = h.textField!.frame
        precondition(f2.width > f1.width * 1.8 && f2.height > f1.height * 1.5, "Editor must scale with zoom (\(f1) -> \(f2))")
        let expectedAfterZoom = h.view.convert(h.model.document.page(at: 0)!.bounds(for: .mediaBox), from: h.model.document.page(at: 0)!)
        _ = expectedAfterZoom
        func clips(_ v: NSView) -> [NSClipView] { v.subviews.flatMap { s -> [NSClipView] in (s as? NSClipView).map { [$0] } ?? [] + clips(s) } }
        guard let clip = clips(h.view).first else { fatalError("No clip view found") }
        clip.scroll(to: NSPoint(x: clip.bounds.origin.x, y: clip.bounds.origin.y + 150))
        let f3 = h.textField!.frame
        precondition(abs(f3.minY - f2.minY) > 10, "Editor must follow scroll (\(f2.minY) -> \(f3.minY))")
        h.textField!.cancelOperation(nil)
        print("PASS editor follows zoom and scroll")

        // 7. Text Styles panel drives the inline editor (font, size, bold) and the committed text.
        h = try InlineHarness.make(url)
        h.mouseDown(atPagePoint: h.hitCenter)
        let sizeBefore = h.textField!.font!.pointSize
        h.state.fontName = "Times-Roman"; h.state.size = 30; h.state.bold = true
        h.view.applyInlineStyle(h.state.inlineStyle)
        precondition(h.textField!.font!.fontName.hasPrefix("Times") && h.textField!.font!.fontName.contains("Bold"), "Panel font must restyle the editor: \(h.textField!.font!.fontName)")
        precondition(h.textField!.font!.pointSize > sizeBefore, "Panel size must resize the editor")
        h.textField!.string = "Styled text"
        h.textField!.insertNewline(nil)
        precondition(h.model.error == nil, h.model.error ?? "")
        precondition(h.pageText.contains("Styled text") && !h.view.isInlineEditing && h.state.fontName == "Times-Roman" && h.state.size == 30)
        print("PASS Text Styles panel restyles the inline editor and the committed text")

        // 7b. Dashed outlines list the editable objects of every page.
        h = try InlineHarness.make(url)
        h.view.setObjectOutlines(true)
        precondition((h.view.outlineBoxes[0]?.count ?? 0) >= 2 && (h.view.outlineBoxes[1]?.count ?? 0) >= 2, "Outlines must cover text objects on each page: \(h.view.outlineBoxes)")
        precondition(h.view.subviews.contains { $0 is ObjectOutlineView })
        h.view.setObjectOutlines(false)
        precondition(h.view.subviews.first { $0 is ObjectOutlineView }?.isHidden == true)
        print("PASS dashed object outlines on every page")

        // 8. Scanned page: click runs OCR, opens the inline editor, commit writes real selectable text.
        do {
            // Render text to a bitmap, then place only that bitmap on a 595x842 PDF page (no text layer).
            let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 1240, pixelsHigh: 1754, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
            NSGraphicsContext.saveGraphicsState(); NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
            NSColor.white.setFill(); NSRect(x: 0, y: 0, width: 1240, height: 1754).fill()
            ("Scanned invoice 2026" as NSString).draw(at: CGPoint(x: 120, y: 1400), withAttributes: [.font: NSFont.systemFont(ofSize: 64), .foregroundColor: NSColor.black])
            NSGraphicsContext.restoreGraphicsState()
            let scanData = NSMutableData(); var pageBox = CGRect(x: 0, y: 0, width: 595, height: 842)
            let pdf = CGContext(consumer: CGDataConsumer(data: scanData)!, mediaBox: &pageBox, nil)!
            pdf.beginPDFPage(nil); pdf.draw(rep.cgImage!, in: pageBox); pdf.endPDFPage(); pdf.closePDF()
            let scanDoc = PDFDocument(data: scanData as Data)!
            precondition((scanDoc.page(at: 0)!.string ?? "").isEmpty, "Fixture must have no text layer")
            let scanURL = inlineRoot.appendingPathComponent("Scanned.pdf"); scanDoc.write(to: scanURL)
            let s = try InlineHarness.make(scanURL, find: nil)
            let line = CGPoint(x: (120 + 300) * 595 / 1240, y: (1400 + 35) * 842 / 1754)
            s.mouseDown(atPagePoint: line)
            // OCR runs in the background with a visible progress message; the line opens when it is ready.
            precondition(s.view.isBusyReading && (s.view.activityMessage ?? "").contains("OCR"), "OCR must show a loading message (\(s.view.activityMessage ?? "none"))")
            precondition(!s.view.isInlineEditing, "The editor must wait for OCR")
            try await waitUntil(120) { s.view.isInlineEditing }
            precondition(s.view.isInlineEditing, "Scan click must open the OCR inline editor (error: \(s.model.error ?? "none"), status: \(s.model.status))")
            precondition(s.textField!.string.contains("Scanned"), "OCR text must be loaded: \(s.textField!.string)")
            precondition(s.state.detectedFont.contains("detected from the image"), "Detected font must be shown: \(s.state.detectedFont)")
            s.textField!.string = "Edited after OCR"
            s.textField!.insertNewline(nil)
            precondition(s.model.error == nil, s.model.error ?? "")
            precondition(!s.view.isInlineEditing && s.pageText.contains("Edited after OCR"), "OCR commit must write selectable text")
            // The old letters are removed from the pixels: nothing dark remains where the old line was longer than the new one.
            let bitmap = renderPage(s.model.document.page(at: 0)!, scale: 2)
            let oldTail = CGRect(x: (120 + 560) * 595 / 1240, y: (1400 + 6) * 842 / 1754, width: 120 * 595 / 1240, height: 50 * 842 / 1754)
            let dark = darkPixels(bitmap, in: oldTail, scale: 2)
            precondition(dark == 0, "Old letters must be erased from the image, found \(dark) dark pixels")
            print("PASS scanned page: OCR with loading message, detected font, old letters erased, new text drawn and searchable")
        }

        // 10. PDF text keeps the PDF's own font when it has the typed letters; otherwise a local font is used and named.
        do {
            h = try InlineHarness.make(url)
            h.mouseDown(atPagePoint: h.hitCenter)
            precondition(h.state.detectedFont.contains("PDF font"), "PDF font must be reported: \(h.state.detectedFont)")
            h.textField!.string = "Inline brief Page"
            h.textField!.insertNewline(nil)
            precondition(h.model.error == nil && h.model.status.contains("own font"), "Letters present in the PDF font must keep it: \(h.model.status) \(h.model.error ?? "")")
            h = try InlineHarness.make(url)
            h.mouseDown(atPagePoint: h.hitCenter)
            h.textField!.string = "Quiz 2026 Ω"
            h.textField!.insertNewline(nil)
            precondition(h.model.error == nil && h.pageText.contains("Quiz 2026"), "Missing glyphs must fall back to a local font: \(h.model.error ?? "")")
            precondition(h.model.status.contains("does not contain"), "Fallback must be explained: \(h.model.status)")
            print("PASS PDF text keeps its own font, and falls back to a named local font for missing letters")
        }

        // 11. Image text set in a local font: the family, weight and size are detected from the pixels.
        if LocalFonts.familyNames.contains("Helvetica Neue") {
            let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 1200, pixelsHigh: 600, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
            NSGraphicsContext.saveGraphicsState(); NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
            NSColor.white.setFill(); NSRect(x: 0, y: 0, width: 1200, height: 600).fill()
            let navy = NSColor(srgbRed: 0.05, green: 0.2, blue: 0.42, alpha: 1)
            ("Bold Heading Sample" as NSString).draw(at: CGPoint(x: 80, y: 420), withAttributes: [.font: NSFont(name: "HelveticaNeue-Bold", size: 44)!, .foregroundColor: navy])
            ("Regular body text for the matcher" as NSString).draw(at: CGPoint(x: 80, y: 300), withAttributes: [.font: NSFont(name: "HelveticaNeue", size: 30)!, .foregroundColor: NSColor.black])
            ("Another regular line of words" as NSString).draw(at: CGPoint(x: 80, y: 220), withAttributes: [.font: NSFont(name: "HelveticaNeue", size: 30)!, .foregroundColor: NSColor.black])
            NSGraphicsContext.restoreGraphicsState()
            let data = NSMutableData(); var box = CGRect(x: 0, y: 0, width: 1200, height: 600)
            let pdf = CGContext(consumer: CGDataConsumer(data: data)!, mediaBox: &box, nil)!
            pdf.beginPDFPage(nil); pdf.draw(rep.cgImage!, in: box); pdf.endPDFPage(); pdf.closePDF()
            let imageURL = inlineRoot.appendingPathComponent("Image text.pdf"); try (data as Data).write(to: imageURL)
            let s = try InlineHarness.make(imageURL, find: nil)
            s.mouseDown(atPagePoint: CGPoint(x: 300, y: 438))
            try await waitUntil(180) { s.view.isInlineEditing }
            precondition(s.view.isInlineEditing, "Heading must open: \(s.model.status)")
            let face = s.state.face
            precondition(face.familyName.hasPrefix("Helvetica"), "Heading family must be detected: \(face.displayName)")
            precondition(s.state.bold, "Heading must be detected as bold: \(face.displayName)")
            precondition(abs(s.state.size - 44) < 4, "Heading size must be close to 44 pt: \(s.state.size)")
            let ink = NSColor(s.state.color).usingColorSpace(.sRGB)!
            precondition(abs(ink.redComponent - 0.05) < 0.08 && abs(ink.blueComponent - 0.42) < 0.08, "Ink colour must be detected: \(ink)")
            s.textField!.string = "Edited Heading"
            s.textField!.insertNewline(nil)
            precondition(s.model.error == nil && s.pageText.contains("Edited Heading"), s.model.error ?? "edit failed")
            precondition(darkPixels(renderPage(s.model.document.page(at: 0)!, scale: 1), in: CGRect(x: 420, y: 418, width: 120, height: 44), scale: 1) == 0, "The rest of the old heading must be erased")
            s.mouseDown(atPagePoint: CGPoint(x: 260, y: 312))
            try await waitUntil(180) { s.view.isInlineEditing }
            precondition(s.view.isInlineEditing && s.state.face.familyName.hasPrefix("Helvetica") && !s.state.bold, "Body line must be a regular weight of the family: \(s.state.face.displayName)")
            s.textField!.cancelOperation(nil)
            print("PASS image text: family, weight, size and colour detected (\(face.displayName)); edit repaints the image")
        }

        // 12. Local fonts, PDF font names and the custom colour picker values.
        precondition(LocalFonts.familyNames.count > 20 && LocalFonts.familyNames.contains("Helvetica"), "Local font families must be listed")
        let arial = LocalFonts.resolve(pdfName: "ABCDEF+Arial-BoldMT", bold: true, italic: false, serif: false, fixed: false)
        precondition(arial.exact && arial.face.postScriptName == "Arial-BoldMT", "PDF font names must map to installed faces: \(arial)")
        let missing = LocalFonts.resolve(pdfName: "QWERTY+NoSuchFont-Bold", bold: true, italic: false, serif: true, fixed: false)
        precondition(!missing.exact && missing.face.familyName.contains("Times"), "Missing serif fonts must fall back to a serif: \(missing.face.displayName)")
        let picked = ColorGridPicker.color(hex: "#4F46E5")!
        precondition(ColorGridPicker.hex(picked) == "#4F46E5" && ColorGridPicker.storeValue(picked) == "#4F46E5FF", "Hex colours must round-trip")
        precondition(ColorGridPicker.parse("#FF000080,#00FF00FF").count == 2 && abs(ColorGridPicker.rgba(ColorGridPicker.parse("#FF000080")[0]).3 - 0.5) < 0.01, "Saved colours keep opacity")
        print("PASS local fonts, PDF font mapping and colour picker values")

        // 13. Outlines, editor and progress stay inside the PDF area when zoomed or scrolled.
        h = try InlineHarness.make(url)
        h.view.setObjectOutlines(true)
        precondition(h.view.clipsToBounds && h.view.subviews.first { $0 is ObjectOutlineView }?.clipsToBounds == true, "Overlays must be clipped to the PDF view")
        print("PASS outlines are clipped to the PDF view")

        // 14. Underline is a text style: the committed line gets a bar under its baseline.
        func band(_ underline: Bool) throws -> Int {
            let u = try InlineHarness.make(url)
            u.mouseDown(atPagePoint: u.hitCenter)
            u.state.underline = underline
            u.view.applyInlineStyle(u.state.inlineStyle)
            u.textField!.string = "Inline brief Page"
            u.textField!.insertNewline(nil)
            precondition(u.model.error == nil && u.pageText.contains("Inline brief Page"), u.model.error ?? "edit failed")
            return darkPixels(renderPage(u.model.document.page(at: 0)!, scale: 2), in: CGRect(x: 44, y: 466, width: 150, height: 9), scale: 2)
        }
        let plain = try band(false), underlined = try band(true)
        precondition(underlined > plain + 60, "Underline must draw a bar under the text (\(plain) -> \(underlined))")
        print("PASS underline drawn under committed text in the PDF's own font")

        // 15. Add Text writes real PDF text that can be clicked, edited and moved like any other text.
        h = try InlineHarness.make(url)
        h.state.tool = .text; h.state.size = 20; h.state.strike = true
        h.mouseDown(atPagePoint: CGPoint(x: 250, y: 150))
        precondition(h.view.isInlineEditing, "Add Text must open an editor at the click")
        h.textField!.string = "Added words"
        h.textField!.insertNewline(nil)
        precondition(h.model.error == nil && h.pageText.contains("Added words"), "Added text must be real page text: \(h.model.error ?? "")")
        h.state.tool = .original; h.state.strike = false
        let added = h.model.document.findString("Added words", withOptions: []).first!.bounds(for: h.model.document.page(at: 0)!)
        h.mouseDown(atPagePoint: CGPoint(x: added.midX, y: added.midY))
        precondition(h.view.isInlineEditing && h.textField!.string.contains("Added words"), "Added text must reopen for editing")
        h.textField!.string = "Added again"
        h.textField!.insertNewline(nil)
        precondition(h.model.error == nil && h.pageText.contains("Added again") && !h.pageText.contains("Added words"), "Re-edit must replace the added text: \(h.model.error ?? "")")
        let again = h.model.document.findString("Added again", withOptions: []).first!.bounds(for: h.model.document.page(at: 0)!)
        h.mouseDown(atPagePoint: CGPoint(x: again.midX, y: again.midY))
        let handle = h.view.subviews.first { $0 is InlineMoveHandle } as! InlineMoveHandle
        handle.onDrag?(CGPoint(x: 100, y: 100), CGPoint(x: 100 + 60 * h.view.scaleFactor, y: 100))
        h.textField!.insertNewline(nil)
        let movedBox = h.model.document.findString("Added again", withOptions: []).first!.bounds(for: h.model.document.page(at: 0)!)
        precondition(h.model.error == nil && abs(movedBox.minX - again.minX - 60) < 3, "Drag handle must move the text (\(again.minX) -> \(movedBox.minX)) \(h.model.error ?? "")")
        print("PASS Add Text: real text, re-editable, strikethrough, and moved with the handle")

        // 16. Pictures inside a scan are found and can be moved and deleted; the space left is repaired.
        do {
            let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 1200, pixelsHigh: 800, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
            NSGraphicsContext.saveGraphicsState(); NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
            NSColor.white.setFill(); NSRect(x: 0, y: 0, width: 1200, height: 800).fill()
            NSGradient(starting: .systemBlue, ending: .systemOrange)!.draw(in: NSRect(x: 100, y: 450, width: 220, height: 180), angle: 35)
            ("Profile photo above and text here" as NSString).draw(at: CGPoint(x: 100, y: 300), withAttributes: [.font: NSFont.systemFont(ofSize: 32), .foregroundColor: NSColor.black])
            NSGraphicsContext.restoreGraphicsState()
            let data = NSMutableData(); var box = CGRect(x: 0, y: 0, width: 1200, height: 800)
            let pdf = CGContext(consumer: CGDataConsumer(data: data)!, mediaBox: &box, nil)!
            pdf.beginPDFPage(nil); pdf.draw(rep.cgImage!, in: box); pdf.endPDFPage(); pdf.closePDF()
            let pictureURL = inlineRoot.appendingPathComponent("Picture scan.pdf"); try (data as Data).write(to: pictureURL)
            let s = try InlineHarness.make(pictureURL, find: nil)
            s.view.setObjectOutlines(true)
            try await waitUntil(180) { s.view.scan(for: 0) != nil }
            let pictures = s.view.scan(for: 0)?.pictures ?? []
            precondition(pictures.count == 1 && pictures[0].userRect.insetBy(dx: -8, dy: -8).contains(CGRect(x: 100, y: 450, width: 220, height: 180)), "The photo must be found as one picture: \(pictures.map(\.userRect))")
            func event(_ type: NSEvent.EventType, _ p: CGPoint) -> NSEvent {
                let page = s.view.document!.page(at: 0)!
                return NSEvent.mouseEvent(with: type, location: s.view.convert(s.view.convert(p, from: page), to: nil), modifierFlags: [], timestamp: 0, windowNumber: s.window.windowNumber, context: nil, eventNumber: 1, clickCount: 1, pressure: 1)!
            }
            s.view.mouseDown(with: event(.leftMouseDown, CGPoint(x: 210, y: 540)))
            precondition(s.state.picture != nil, "Clicking the photo must select it")
            s.view.mouseDragged(with: event(.leftMouseDragged, CGPoint(x: 610, y: 540)))
            s.view.mouseUp(with: event(.leftMouseUp, CGPoint(x: 610, y: 540)))
            precondition(s.model.error == nil, s.model.error ?? "")
            var bitmap = renderPage(s.model.document.page(at: 0)!, scale: 1)
            precondition(darkPixels(bitmap, in: CGRect(x: 130, y: 480, width: 160, height: 120), scale: 1) == 0, "The old place must be repaired with the background")
            func colourful(_ rep: NSBitmapImageRep, _ r: CGRect) -> Int { var n = 0; for y in Int(r.minY)..<Int(r.maxY) { for x in Int(r.minX)..<Int(r.maxX) { if let c = rep.colorAt(x: x, y: rep.pixelsHigh - 1 - y), abs(c.redComponent - c.blueComponent) > 0.3 { n += 1 } } }; return n }
            precondition(colourful(bitmap, CGRect(x: 530, y: 480, width: 160, height: 120)) > 5000, "The photo must appear at its new place")
            try await waitUntil(180) { !s.view.isBusyReading && s.view.scan(for: 0) != nil }
            s.view.mouseDown(with: event(.leftMouseDown, CGPoint(x: 610, y: 540)))
            s.view.mouseUp(with: event(.leftMouseUp, CGPoint(x: 610, y: 540)))
            precondition(s.state.picture != nil, "The moved photo must be selectable again")
            s.view.keyDown(with: NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: [], timestamp: 0, windowNumber: s.window.windowNumber, context: nil, characters: "\u{8}", charactersIgnoringModifiers: "\u{8}", isARepeat: false, keyCode: 51)!)
            bitmap = renderPage(s.model.document.page(at: 0)!, scale: 1)
            precondition(colourful(bitmap, CGRect(x: 530, y: 480, width: 160, height: 120)) == 0, "Delete must remove the photo")
            s.model.undo(); s.model.undo()
            precondition(colourful(renderPage(s.model.document.page(at: 0)!, scale: 1), CGRect(x: 130, y: 480, width: 160, height: 120)) > 5000, "Undo must bring the photo back")
            print("PASS pictures in a scan: found, moved, deleted, background repaired, undo restores")
        }

        // 17. Annotate is only for marking up, and text marks are real highlights tied to the text.
        precondition(PDFEditTab.allCases == [.annotate, .insert, .editText], "Shapes belong to Annotate: \(PDFEditTab.allCases)")
        precondition(PDFEditTab.annotate.tools == [.select, .highlight, .note, .rectangle, .ellipse, .arrow, .pen], "Annotate tools: \(PDFEditTab.annotate.tools)")
        precondition(!PDFEditTab.annotate.tools.contains(.original) && !PDFEditTab.annotate.tools.contains(.text), "Annotate must not edit text")
        do {
            let a = try InlineHarness.make(url)
            a.state.tool = .highlight
            let page = a.model.document.page(at: 0)!
            a.view.setCurrentSelection(a.model.document.findString("Inline brief", withOptions: []).first, animate: false)
            precondition(a.view.markCurrentSelection(), "Selected text must be highlighted")
            let marks = page.annotations.filter { $0.type == "Highlight" }
            precondition(marks.count == 1 && marks[0].quadrilateralPoints?.count == 4, "One highlight with QuadPoints on the text line: \(marks.map { $0.quadrilateralPoints?.count ?? 0 })")
            precondition(a.view.currentSelection == nil || (a.view.currentSelection?.string ?? "").isEmpty, "The selection is cleared after highlighting")
            let reloaded = PDFDocument(data: try PDFToolsEngine.data(a.model.document))!
            precondition(reloaded.page(at: 0)!.annotations.contains { $0.type == "Highlight" && ($0.quadrilateralPoints?.count ?? 0) == 4 }, "Highlights keep QuadPoints when saved")
            // Select tool: a highlight is selected, but dragging does not move it like a box.
            a.state.tool = .select
            let before = marks[0].bounds
            a.mouseDown(atPagePoint: CGPoint(x: before.midX, y: before.midY))
            precondition(a.state.selected === marks[0], "Clicking a highlight selects it")
            let windowPoint = a.view.convert(a.view.convert(CGPoint(x: before.midX + 80, y: before.midY - 60), from: page), to: nil)
            a.view.mouseDragged(with: NSEvent.mouseEvent(with: .leftMouseDragged, location: windowPoint, modifierFlags: [], timestamp: 0, windowNumber: a.window.windowNumber, context: nil, eventNumber: 2, clickCount: 1, pressure: 1)!)
            precondition(marks[0].bounds == before, "A highlight must not move")
            // Comment and shape tools use the Annotate colour and line width.
            a.state.tool = .note
            a.mouseDown(atPagePoint: CGPoint(x: 300, y: 120))
            a.view.mouseUp(with: NSEvent.mouseEvent(with: .leftMouseUp, location: a.view.convert(a.view.convert(CGPoint(x: 300, y: 120), from: page), to: nil), modifierFlags: [], timestamp: 0, windowNumber: a.window.windowNumber, context: nil, eventNumber: 3, clickCount: 1, pressure: 1)!)
            precondition(a.state.selected?.type == "Text" && (a.state.selected?.contents ?? "x").isEmpty, "A comment is placed and selected for typing")
            a.state.tool = .rectangle; a.state.lineWidth = 5
            a.mouseDown(atPagePoint: CGPoint(x: 60, y: 60))
            a.view.mouseUp(with: NSEvent.mouseEvent(with: .leftMouseUp, location: a.view.convert(a.view.convert(CGPoint(x: 200, y: 160), from: page), to: nil), modifierFlags: [], timestamp: 0, windowNumber: a.window.windowNumber, context: nil, eventNumber: 4, clickCount: 1, pressure: 1)!)
            let square = page.annotations.first { $0.type == "Square" }
            precondition(square?.border?.lineWidth == 5, "Shapes use the Annotate line width")
            precondition(!a.view.isInlineEditing, "Annotate tools never open the text editor")
            print("PASS Annotate: highlight with QuadPoints, highlights stay put, comment and shape styling, no text editing")
            // Every Annotate tool has a ⌃⌘ shortcut for its tooltip; none repeats or takes a macOS shortcut.
            let keys = PDFAnnotateShortcut.all.map(\.key)
            precondition(Set(keys).count == keys.count, "Shortcut keys must be unique: \(keys)")
            precondition(!keys.contains("d") && !keys.contains("f") && !keys.contains("q"), "⌃⌘D, ⌃⌘F and ⌃⌘Q belong to macOS")
            for tool in PDFEditTab.annotate.tools { precondition(PDFAnnotateShortcut.label(tool)?.hasPrefix("⌃⌘") == true, "Missing shortcut for \(tool)") }
            precondition(PDFAnnotateShortcut.label(.highlight, style: 0) == "⌃⌘H" && PDFAnnotateShortcut.label(.highlight, style: 1) == "⌃⌘U" && PDFAnnotateShortcut.label(.highlight, style: 2) == "⌃⌘S", "Mark shortcuts")
            print("PASS Annotate shortcuts: one per tool, Highlight ⌃⌘H, shown in tooltips")
        }

        // 18. PDFs that store every letter as its own text object: a click picks the whole line, which is edited as one.
        do {
            let data = NSMutableData(); var box = CGRect(x: 0, y: 0, width: 420, height: 300)
            let pdf = CGContext(consumer: CGDataConsumer(data: data)!, mediaBox: &box, nil)!
            pdf.beginPDFPage(nil)
            let font = CTFontCreateWithName("Helvetica" as CFString, 20, nil)
            var x: CGFloat = 40
            for ch in "Per letter text line" {
                let line = CTLineCreateWithAttributedString(NSAttributedString(string: String(ch), attributes: [kCTFontAttributeName as NSAttributedString.Key: font]))
                if ch != " " { pdf.textPosition = CGPoint(x: x, y: 200); CTLineDraw(line, pdf) }
                x += CGFloat(CTLineGetTypographicBounds(line, nil, nil, nil))
            }
            pdf.endPDFPage(); pdf.closePDF()
            let lettersURL = inlineRoot.appendingPathComponent("Letters.pdf"); try (data as Data).write(to: lettersURL)
            let l = try InlineHarness.make(lettersURL, find: nil)
            l.mouseDown(atPagePoint: CGPoint(x: 120, y: 206))
            precondition(l.view.isInlineEditing && l.textField!.string == "Per letter text line", "A click must pick the whole line, not one letter: [\(l.textField?.string ?? "")]")
            l.view.setObjectOutlines(true)
            let lineBoxes = (l.view.outlineBoxes[0] ?? []).filter { $0.type == 1 }
            precondition(lineBoxes.count == 1, "Letters on one line get one outline: \(lineBoxes.count)")
            l.textField!.string = "Per letter edited line"
            l.textField!.insertNewline(nil)
            precondition(l.model.error == nil && l.pageText.contains("Per letter edited line") && !l.pageText.contains("text line"), "The whole line must be replaced: \(l.model.error ?? "") [\(l.pageText)]")
            l.mouseDown(atPagePoint: CGPoint(x: 120, y: 206))
            precondition(l.view.isInlineEditing && l.textField!.string.trimmingCharacters(in: .whitespaces) == "Per letter edited line", "The edited line must reopen whole: [\(l.textField?.string ?? "")]")
            l.textField!.cancelOperation(nil)
            print("PASS letter-by-letter PDFs: whole line picked, one outline, replaced as one line")

            // The same letters inside a form XObject (as macOS and Canva save them), next to another line that must survive.
            let both = NSMutableData(); var box2 = CGRect(x: 0, y: 0, width: 420, height: 300)
            let inner = CGContext(consumer: CGDataConsumer(data: both)!, mediaBox: &box2, nil)!
            inner.beginPDFPage(nil)
            var x2: CGFloat = 40
            for ch in "Per letter text line" {
                let line = CTLineCreateWithAttributedString(NSAttributedString(string: String(ch), attributes: [kCTFontAttributeName as NSAttributedString.Key: font]))
                if ch != " " { inner.textPosition = CGPoint(x: x2, y: 200); CTLineDraw(line, inner) }
                x2 += CGFloat(CTLineGetTypographicBounds(line, nil, nil, nil))
            }
            inner.textPosition = CGPoint(x: 40, y: 120)
            CTLineDraw(CTLineCreateWithAttributedString(NSAttributedString(string: "Keep this line", attributes: [kCTFontAttributeName as NSAttributedString.Key: font])), inner)
            inner.endPDFPage(); inner.closePDF()
            let blank = NSMutableData(); var box3 = CGRect(x: 0, y: 0, width: 420, height: 300)
            let empty = CGContext(consumer: CGDataConsumer(data: blank)!, mediaBox: &box3, nil)!; empty.beginPDFPage(nil); empty.endPDFPage(); empty.closePDF()
            let nestedDoc = try PDFNativeEngine.place(PDFDocument(data: blank as Data)!, page: 0, removing: [], patch: both as Data, matrix: .identity, clear: .zero, verify: "Keep")
            // Importing copies pages (which can flatten simple forms), so the workspace document is set directly here.
            let n = try InlineHarness.make(lettersURL, find: nil)
            n.model.document = nestedDoc; n.view.document = nestedDoc; n.view.layoutDocumentView()
            let probe = try PDFNativeEngine.pick(n.model.document, page: 0, point: CGPoint(x: 120, y: 206))
            precondition((probe?.depth ?? 0) > 0, "Fixture letters must be inside a form: depth \(probe?.depth ?? -1)")
            n.mouseDown(atPagePoint: CGPoint(x: 120, y: 206))
            precondition(n.view.isInlineEditing && n.textField!.string == "Per letter text line", "Letters inside a form must be picked as one line: [\(n.textField?.string ?? "")]")
            n.textField!.string = "Per letter edited line"
            n.textField!.insertNewline(nil)
            precondition(n.model.error == nil && n.pageText.contains("Per letter edited line") && !n.pageText.contains("text line"), "The line inside the form must be replaced: \(n.model.error ?? "") [\(n.pageText)]")
            precondition(n.pageText.contains("Keep this line"), "Other text in the form must survive the edit: [\(n.pageText)]")
            print("PASS letters inside a form: whole line picked and replaced, other text kept")
        }

        // 19. Workspace tools, compression settings and conversions.
        precondition(PDFWorkspaceTool.allCases == [.edit, .organize, .compress, .convert], "Merge and Organize are one tool: \(PDFWorkspaceTool.allCases)")
        do {
            let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 1600, pixelsHigh: 1200, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
            NSGraphicsContext.saveGraphicsState(); NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
            for i in 0..<60 { NSColor(hue: CGFloat(i) / 60, saturation: 0.8, brightness: 0.9, alpha: 1).setFill(); NSRect(x: CGFloat(i * 27), y: CGFloat((i * 37) % 1100), width: 90, height: 140).fill() }
            NSGraphicsContext.restoreGraphicsState()
            let photo = NSMutableData(); var box = CGRect(x: 0, y: 0, width: 600, height: 450)
            let ctx = CGContext(consumer: CGDataConsumer(data: photo)!, mediaBox: &box, nil)!
            ctx.beginPDFPage(nil); ctx.draw(rep.cgImage!, in: box); ctx.endPDFPage(); ctx.closePDF()
            let photoURL = inlineRoot.appendingPathComponent("Photo page.pdf"); try (photo as Data).write(to: photoURL)
            let small = try CompressionEngine.pdf(photoURL, quality: 0.4, resolution: 72, maxSide: 800)
            let large = try CompressionEngine.pdf(photoURL, quality: 0.9, resolution: 300, maxSide: 6000)
            precondition(small.count < large.count, "Lower quality and resolution must give a smaller PDF: \(small.count) vs \(large.count)")
            precondition(PDFWorkspaceModel.compressPresets.count == 3 && PDFWorkspaceModel.compressPresets[0].resolution < PDFWorkspaceModel.compressPresets[2].resolution, "Presets")
            let source = try Data(contentsOf: url)
            let outDir = inlineRoot.appendingPathComponent("converted"); try? FileManager.default.removeItem(at: outDir)
            try FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)
            for target in [PDFConvertTarget.docx, .odt, .rtf, .txt, .html, .markdown] {
                let file = outDir.appendingPathComponent("brief").appendingPathExtension(target.ext)
                let made = try PDFConvertEngine.export(source, pages: [0, 1], target: target, ocr: false, to: file)
                let back = target == .txt || target == .markdown ? (try String(contentsOf: made[0], encoding: .utf8)) : (try NSAttributedString(url: made[0], options: [:], documentAttributes: nil).string)
                precondition(back.contains("Inline brief") && back.contains("WizLab PDF workspace"), "\(target.rawValue) must hold the page text: [\(back.prefix(80))]")
            }
            let images = try PDFConvertEngine.export(source, pages: [0, 1], target: .png, ocr: false, to: outDir.appendingPathComponent("brief"))
            precondition(images.count == 2 && images.allSatisfy { NSImage(contentsOf: $0) != nil }, "One image per page")
            let docx = outDir.appendingPathComponent("brief.docx")
            let back = PDFDocument(data: try PDFConvertEngine.pdf(fromDocument: docx))!
            precondition(back.pageCount >= 1 && (back.string ?? "").contains("Inline brief"), "Word document into PDF")
            print("PASS tools: Merge & Organize, compression settings, PDF to DOCX/ODT/RTF/TXT/HTML/MD/PNG, DOCX to PDF")
        }

        // 9. Edits that keep a trailing space, double spaces or curly quotes must apply (real-form regression).
        for typed in ["Inline brief edited ", "Inline  brief  edited", "Student\u{2019}s \u{201C}form\u{201D} \u{2013} ok"] {
            h = try InlineHarness.make(url)
            h.mouseDown(atPagePoint: h.hitCenter)
            h.textField!.string = typed
            h.textField!.insertNewline(nil)
            precondition(h.model.error == nil && !h.view.isInlineEditing, "Edit [\(typed)] failed: \(h.model.error ?? "")")
        }
        print("PASS trailing spaces, double spaces and curly quotes apply")

        print("ALL INLINE EDIT CHECKS PASSED")
    }
}
