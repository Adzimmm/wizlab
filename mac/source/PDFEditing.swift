import SwiftUI
import AppKit
import PDFKit
import Vision

enum PDFEditTool: String, CaseIterable, Identifiable {
    case original = "Edit Content", select = "Select / Move", text = "Add Text", note = "Comment", highlight = "Highlight", rectangle = "Rectangle", ellipse = "Ellipse", arrow = "Arrow", pen = "Draw / Signature"
    var id: String { rawValue }
    var icon: String { switch self { case .original: return "character.cursor.ibeam"; case .select: return "cursorarrow"; case .text: return "textformat"; case .note: return "text.bubble"; case .highlight: return "highlighter"; case .rectangle: return "rectangle"; case .ellipse: return "circle"; case .arrow: return "arrow.up.right"; case .pen: return "pencil.tip" } }
}
@MainActor final class PDFEditState: ObservableObject {
    @Published var tool: PDFEditTool = .original
    @Published var text = "Your text"
    @Published var size: Double = 18
    @Published var color = Color.black
    @Published var bold = false
    @Published var italic = false
    /// PostScript name of the chosen local face. Bold and Italic pick the matching member of its family.
    @Published var fontName = "Helvetica"
    /// Optical size pinned for variable fonts, when it was detected from image text.
    @Published var opticalSize: Double? = nil
    /// Extra space between characters, in points.
    @Published var tracking: Double = 0
    /// Original PDF text keeps the PDF's own font while it can draw the typed characters.
    @Published var keepOriginalFont = true
    /// What was detected for the selected text, shown in the Text Styles panel.
    @Published var detectedFont = ""
    /// Underline and strikethrough for edited and added text.
    @Published var underline = false
    @Published var strike = false
    /// The picture selected on the page (in a scan's pixels or a separate image object).
    @Published var picture: PictureSelection?
    @Published var alignment = 0
    /// Annotate: colour of comments, shapes and drawings, their line width, and the kind and colour of text marks.
    @Published var annotationColor = Color(red: 0.89, green: 0.19, blue: 0.19)
    @Published var lineWidth: Double = 2
    @Published var highlightColor = Color(red: 1, green: 0.85, blue: 0.2)
    /// 0 highlight, 1 underline, 2 strikethrough.
    @Published var markStyle = 0
    var markType: PDFAnnotationSubtype { markStyle == 1 ? .underline : markStyle == 2 ? .strikeOut : .highlight }
    @Published var selected: PDFAnnotation?
    @Published var ocrText = ""
    @Published var original: PDFOriginalObject?
    @Published var offsetX: Double = 0
    @Published var offsetY: Double = 0
    @Published var scale: Double = 1
    @Published var rotation: Double = 0
    @Published var crop: Double = 0

    /// The face actually used: `fontName`, or the member of its family that matches the Bold and Italic buttons.
    var face: FontFace { Self.face(fontName, opticalSize: opticalSize, bold: bold, italic: italic) }
    static func weight(of font: CTFont) -> Double { ((CTFontCopyTraits(font) as? [CFString: Any])?[kCTFontWeightTrait] as? NSNumber)?.doubleValue ?? 0 }
    static func face(_ name: String, opticalSize: Double?, bold: Bool, italic: Bool) -> FontFace {
        let base = FontFace(postScriptName: name, opticalSize: opticalSize)
        let font = base.ctFont(size: 12)
        let traits = CTFontGetSymbolicTraits(font), weight = weight(of: font)
        let isBold = traits.contains(.traitBold) || weight >= 0.23, isItalic = traits.contains(.traitItalic)
        guard isBold != bold || isItalic != italic else { return base }
        let wanted = bold ? max(0.4, weight) : (isBold ? 0 : weight)
        guard let member = LocalFonts.face(family: base.familyName, weight: wanted, italic: italic) else { return base }
        return FontFace(postScriptName: member.postScriptName, opticalSize: opticalSize)
    }
    /// Uses `face` and sets the Bold and Italic buttons to match it.
    func choose(_ face: FontFace) {
        let font = face.ctFont(size: 12)
        let traits = CTFontGetSymbolicTraits(font)
        fontName = face.postScriptName; opticalSize = face.opticalSize
        bold = traits.contains(.traitBold) || Self.weight(of: font) >= 0.23
        italic = traits.contains(.traitItalic)
    }
    var inlineStyle: InlineTextStyle {
        let c = NSColor(color).usingColorSpace(.sRGB) ?? .black
        let f = face
        return InlineTextStyle(fontName: f.postScriptName, opticalSize: f.opticalSize, size: size, bold: bold, italic: italic,
                               color: [Int((c.redComponent * 255).rounded()), Int((c.greenComponent * 255).rounded()), Int((c.blueComponent * 255).rounded())],
                               alpha: Double(c.alphaComponent), tracking: tracking, underline: underline, strike: strike)
    }
    var font: NSFont { face.nsFont(size: size) }
    /// Colour and line width for comments, shapes and drawings made with Annotate.
    func styleMark(_ annotation: PDFAnnotation) {
        annotation.color = NSColor(annotationColor)
        let border = PDFBorder(); border.lineWidth = CGFloat(lineWidth); annotation.border = border
    }
    /// Text marks (highlight, underline, strikethrough) are tied to the text: they are selected, not moved or resized.
    static func isTextMark(_ annotation: PDFAnnotation?) -> Bool { ["Highlight", "Underline", "StrikeOut", "Squiggly"].contains(annotation?.type ?? "") }
    func style(_ annotation: PDFAnnotation) {
        annotation.color = NSColor(color)
        if annotation.type == "FreeText" {
            annotation.font = font; annotation.fontColor = NSColor(color); annotation.color = .clear
            annotation.contents = text
            annotation.alignment = alignment == 1 ? .center : alignment == 2 ? .right : .left
        }
    }
}

/// Text view used for in-place editing of an original PDF text object.
/// Enter commits (insertNewline:), Escape cancels (cancelOperation:).
@MainActor final class InlineTextField: NSTextView {
    var onCommit: (() -> Void)?
    var onCancel: (() -> Void)?
    var onChange: (() -> Void)?
    override func insertNewline(_ sender: Any?) { onCommit?() }
    override func insertLineBreak(_ sender: Any?) { onCommit?() }
    override func cancelOperation(_ sender: Any?) { onCancel?() }
    override func didChangeText() { super.didChangeText(); onChange?() }
}

/// Style chosen in the Text Styles panel; drives the inline editor preview and the committed text.
struct InlineTextStyle: Equatable {
    /// PostScript name of the resolved face (bold and italic already applied).
    var fontName = "Helvetica"
    var opticalSize: Double? = nil
    var size: Double = 12
    var bold = false
    var italic = false
    var color: [Int] = [0, 0, 0]
    var alpha: Double = 1
    var tracking: Double = 0
    var underline = false
    var strike = false
    var face: FontFace { FontFace(postScriptName: fontName, opticalSize: opticalSize) }
    var nsColor: NSColor { NSColor(srgbRed: CGFloat(color[0]) / 255, green: CGFloat(color[1]) / 255, blue: CGFloat(color[2]) / 255, alpha: CGFloat(alpha)) }
    var postScriptName: String { fontName }
    /// Closest standard PDF font, used only when the PDF engine cannot embed local fonts.
    var standardFont: String {
        let family = face.familyName.lowercased()
        if family.contains("courier") || family.contains("mono") { return bold ? (italic ? "Courier-BoldOblique" : "Courier-Bold") : (italic ? "Courier-Oblique" : "Courier") }
        if family.contains("times") || family.contains("georgia") || family.contains("garamond") || family.contains("serif") && !family.contains("sans") { return bold ? (italic ? "Times-BoldItalic" : "Times-Bold") : (italic ? "Times-Italic" : "Times-Roman") }
        return bold ? (italic ? "Helvetica-BoldOblique" : "Helvetica-Bold") : (italic ? "Helvetica-Oblique" : "Helvetica")
    }
}

@MainActor final class InlineEditSession {
    let object: PDFOriginalObject
    var style: InlineTextStyle
    let initialStyle: InlineTextStyle
    let textView: InlineTextField
    var tokens: [NSObjectProtocol] = []
    /// Image text: the page scan and the analysis of the line's letters.
    var scan: PDFPageScan?
    var analysis: InkAnalysis?
    var match: InkFontMatch?
    /// Move made with the editor's drag handle, in PDF points.
    var offset: CGPoint = .zero
    /// Text being added with the Add Text tool (no object exists yet).
    var isNew = false
    /// Text box annotation from an earlier version, edited in place.
    var annotation: PDFAnnotation?
    init(object: PDFOriginalObject, style: InlineTextStyle, textView: InlineTextField) {
        self.object = object; self.textView = textView; self.style = style; self.initialStyle = style
    }
    var changedStyle: Bool { style != initialStyle }
}

/// Floating progress message over the page while OCR or font detection runs.
@MainActor final class EditActivityView: NSVisualEffectView {
    private let spinner = NSProgressIndicator()
    private let label = NSTextField(labelWithString: "")
    private let stack: NSStackView
    init() {
        stack = NSStackView(views: [spinner, label])
        super.init(frame: NSRect(x: 0, y: 0, width: 240, height: 40))
        material = .hudWindow; blendingMode = .withinWindow; state = .active
        wantsLayer = true; layer?.cornerRadius = 10; layer?.masksToBounds = true
        spinner.style = .spinning; spinner.controlSize = .small; spinner.isIndeterminate = true
        label.font = .systemFont(ofSize: 13, weight: .medium); label.textColor = .labelColor
        stack.orientation = .horizontal; stack.spacing = 10; stack.edgeInsets = NSEdgeInsets(top: 10, left: 14, bottom: 10, right: 16)
        stack.frame = bounds; stack.autoresizingMask = [.width, .height]
        addSubview(stack)
        setAccessibilityElement(true); setAccessibilityRole(.progressIndicator)
    }
    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    var message: String { label.stringValue }
    func show(_ text: String, in parent: NSView) {
        label.stringValue = text; setAccessibilityLabel(text)
        spinner.startAnimation(nil)
        if isHidden || alphaValue < 1 {
            // Fades in, unless Reduce Motion is on.
            isHidden = false
            if NSWorkspace.shared.accessibilityDisplayShouldReduceMotion { alphaValue = 1 }
            else { alphaValue = 0; NSAnimationContext.runAnimationGroup { context in context.duration = 0.18; animator().alphaValue = 1 } }
        }
        let size = stack.fittingSize
        frame = NSRect(x: ((parent.bounds.width - size.width) / 2).rounded(), y: (parent.bounds.maxY - size.height - 18).rounded(), width: size.width, height: size.height)
    }
    func hide() {
        guard !isHidden else { return }
        spinner.stopAnimation(nil)
        if NSWorkspace.shared.accessibilityDisplayShouldReduceMotion { isHidden = true; return }
        NSAnimationContext.runAnimationGroup({ context in context.duration = 0.18; animator().alphaValue = 0 }, completionHandler: { [weak self] in MainActor.assumeIsolated { if self?.alphaValue == 0 { self?.isHidden = true } } })
    }
}

struct PictureSelection: Equatable {
    let page: Int
    let rect: CGRect
    /// True for a picture found in a scan's pixels; false for a separate image object.
    let scanned: Bool
}

/// A picture being moved or resized: original and current rectangles in PDF points.
struct PictureDrag {
    let page: Int
    let original: CGRect
    var current: CGRect
    let image: CGImage?
    /// 0 move; 1...4 resize from the bottom-left, bottom-right, top-left or top-right corner.
    let mode: Int
    let start: CGPoint
}

/// Drag handle at the corner of the inline editor: moves the text being edited.
@MainActor final class InlineMoveHandle: NSView {
    var onDrag: ((CGPoint, CGPoint) -> Void)?
    private var last: CGPoint?
    override init(frame: NSRect) { super.init(frame: frame); setAccessibilityElement(true); setAccessibilityRole(.button); setAccessibilityLabel("Move text") }
    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }
    override func draw(_ dirtyRect: NSRect) {
        NSColor.controlAccentColor.setFill()
        NSBezierPath(roundedRect: bounds.insetBy(dx: 1, dy: 1), xRadius: 5, yRadius: 5).fill()
        if let symbol = NSImage(systemSymbolName: "arrow.up.and.down.and.arrow.left.and.right", accessibilityDescription: "Move"),
           let tinted = symbol.withSymbolConfiguration(NSImage.SymbolConfiguration(pointSize: 11, weight: .bold).applying(NSImage.SymbolConfiguration(paletteColors: [.white]))) {
            tinted.draw(in: bounds.insetBy(dx: 4, dy: 4))
        }
    }
    override func resetCursorRects() { addCursorRect(bounds, cursor: .openHand) }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func mouseDown(with event: NSEvent) { last = superview?.convert(event.locationInWindow, from: nil); NSCursor.closedHand.set() }
    override func mouseDragged(with event: NSEvent) {
        guard let superview, let last else { return }
        let now = superview.convert(event.locationInWindow, from: nil)
        onDrag?(last, now); self.last = now
    }
    override func mouseUp(with event: NSEvent) { last = nil; NSCursor.openHand.set() }
}

struct PDFObjectBox {
    let rect: CGRect
    /// 1 text, 3 image, 7 invisible OCR text.
    let type: Int
    /// Pixel size for images.
    let pixels: CGSize
}

/// Transparent layer that draws dashed outlines around editable PDF objects and recognised image text.
/// Clicks pass through to the PDF view.
@MainActor final class ObjectOutlineView: NSView {
    weak var pdfView: WizPDFEditView?
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    override func draw(_ dirtyRect: NSRect) {
        guard let pdfView, let document = pdfView.document else { return }
        let boxes = pdfView.outlineBoxes
        func stroke(_ rect: CGRect, on page: PDFPage) {
            let r = convert(pdfView.convert(rect.insetBy(dx: -1.5, dy: -1.5), from: page), from: pdfView)
            guard r.intersects(dirtyRect) else { return }
            let path = NSBezierPath(rect: r); path.lineWidth = 1; path.setLineDash([3, 2], count: 2, phase: 0); path.stroke()
        }
        for page in pdfView.visiblePages where pdfView.showsObjectBoxes {
            let index = document.index(for: page)
            let media = page.bounds(for: .mediaBox)
            let scan = pdfView.scan(for: index)
            NSColor.controlAccentColor.withAlphaComponent(0.7).setStroke()
            for box in boxes[index] ?? [] where box.type != 7 {
                // On scanned pages the recognised lines are outlined instead of the page-size image.
                if scan != nil && box.type == 3 && box.rect.width * box.rect.height >= media.width * media.height * 0.15 { continue }
                stroke(box.rect, on: page)
            }
            if let scan {
                NSColor.systemPurple.withAlphaComponent(0.75).setStroke()
                for line in scan.lines where !line.coveredByText { stroke(line.userRect, on: page) }
                NSColor.systemOrange.withAlphaComponent(0.85).setStroke()
                for picture in scan.pictures { stroke(picture.userRect, on: page) }
            }
        }
        // Selections: a text box or picture with corner handles, and a picture being dragged.
        func frame(_ rect: CGRect, on page: PDFPage, dashed: Bool) {
            let r = convert(pdfView.convert(rect, from: page), from: pdfView)
            NSColor.controlAccentColor.setStroke()
            let path = NSBezierPath(rect: r); path.lineWidth = 1.5
            if dashed { path.setLineDash([5, 3], count: 2, phase: 0) }
            path.stroke()
            NSColor.controlAccentColor.setFill()
            for corner in [CGPoint(x: r.minX, y: r.minY), CGPoint(x: r.maxX, y: r.minY), CGPoint(x: r.minX, y: r.maxY), CGPoint(x: r.maxX, y: r.maxY)] {
                NSBezierPath(rect: CGRect(x: corner.x - 4, y: corner.y - 4, width: 8, height: 8)).fill()
            }
        }
        if let annotation = pdfView.editing?.selected, let page = annotation.page, pdfView.visiblePages.contains(page) {
            if PDFEditState.isTextMark(annotation) {
                // A text mark is not a box: a thin outline shows the selection, without handles.
                NSColor.controlAccentColor.withAlphaComponent(0.8).setStroke()
                let path = NSBezierPath(rect: convert(pdfView.convert(annotation.bounds.insetBy(dx: -1, dy: -1), from: page), from: pdfView)); path.lineWidth = 1; path.stroke()
            } else { frame(annotation.bounds, on: page, dashed: false) }
        }
        if let drag = pdfView.pictureDrag, let page = document.page(at: drag.page) {
            let from = convert(pdfView.convert(drag.original, from: page), from: pdfView)
            NSColor.white.withAlphaComponent(0.55).setFill(); NSBezierPath(rect: from).fill()
            let to = convert(pdfView.convert(drag.current, from: page), from: pdfView)
            if let image = drag.image, let context = NSGraphicsContext.current?.cgContext { context.saveGState(); context.setAlpha(0.9); context.draw(image, in: to); context.restoreGState() }
            frame(drag.current, on: page, dashed: true)
        } else if let picture = pdfView.editing?.picture, let page = document.page(at: picture.page) {
            frame(picture.rect, on: page, dashed: false)
        }
    }
}

@MainActor final class WizPDFEditView: PDFView {
    weak var model: PDFWorkspaceModel?
    private var inline: InlineEditSession?
    var isInlineEditing: Bool { inline != nil }

    // MARK: Object outlines (dashed boxes around editable text and images)
    private(set) var outlineBoxes: [Int: [PDFObjectBox]] = [:]
    private var outlineDocument: ObjectIdentifier?
    private var outlineView: ObjectOutlineView?
    private var outlineTokens: [NSObjectProtocol] = []
    /// Dashed boxes for text, images and recognised lines; shown with the Edit Text tool.
    private(set) var showsObjectBoxes = false
    private(set) var pictureDrag: PictureDrag?
    private var selectedScanPicture: ScanPicture?
    private var selectedImageObject: PDFOriginalObject?
    private var moveHandle: InlineMoveHandle?
    private var highlightPage: PDFPage?
    private var highlightStart: CGPoint?
    private var highlightEnd: CGPoint?

    // MARK: Image text (pages read with OCR)
    private var scans: [Int: PDFPageScan] = [:]
    private var scanning: Set<Int> = []
    private var failedScans: Set<Int> = []
    private var scanDocument: ObjectIdentifier?
    /// After our own edit only the edited page changes, so the other pages keep their scans.
    private var carryOver: (document: ObjectIdentifier, page: Int)?
    private var inkCache: [Int: [Int: (InkAnalysis, InkFontMatch)]] = [:]
    private var pendingClick: (page: Int, point: CGPoint)?
    private var quietRescans: Set<Int> = []
    private var documentFamily: PDFInkText.FamilyEstimate?
    private var familyTask: Task<PDFInkText.FamilyEstimate?, Never>?
    private var familyOwner: String?
    private(set) var detecting = false
    private var activity: EditActivityView?
    /// True while a page is being read with OCR or a font is being detected.
    var isBusyReading: Bool { !scanning.isEmpty || detecting }
    var activityMessage: String? { activity?.isHidden == false ? activity?.message : nil }
    func scan(for page: Int) -> PDFPageScan? { scans[page] }

    /// Reads the object boxes of the current document version once, on the main thread.
    private func refreshBoxes() {
        guard let document, outlineDocument != ObjectIdentifier(document) else { return }
        outlineDocument = ObjectIdentifier(document)
        outlineBoxes = (try? PDFNativeEngine.objectBoxes(document)) ?? [:]
    }

    /// Shows or hides the dashed outlines, and starts reading image text on the visible pages.
    func setObjectOutlines(_ show: Bool) {
        // Everything drawn over the page (outlines, editor, progress) stays inside the PDF area when zoomed or scrolled.
        clipsToBounds = true
        showsObjectBoxes = show
        if !show, editing?.picture != nil { let state = editing; DispatchQueue.main.async { state?.picture = nil } }
        let selection = editing?.selected != nil || pictureDrag != nil
        guard show || selection, document != nil, let model, !model.busy else {
            outlineView?.isHidden = true; updateActivity(); return
        }
        refreshBoxes()
        if outlineView == nil {
            let overlay = ObjectOutlineView(frame: bounds)
            overlay.clipsToBounds = true
            overlay.pdfView = self; overlay.autoresizingMask = [.width, .height]
            addSubview(overlay, positioned: .above, relativeTo: nil)
            outlineView = overlay
            let redraw: @Sendable (Notification) -> Void = { [weak self] _ in MainActor.assumeIsolated { self?.outlineView?.needsDisplay = true; self?.ensureScans() } }
            outlineTokens.append(NotificationCenter.default.addObserver(forName: .PDFViewScaleChanged, object: self, queue: .main, using: redraw))
            outlineTokens.append(NotificationCenter.default.addObserver(forName: .PDFViewPageChanged, object: self, queue: .main, using: redraw))
            for clip in clipViews(in: self) {
                clip.postsBoundsChangedNotifications = true
                outlineTokens.append(NotificationCenter.default.addObserver(forName: NSView.boundsDidChangeNotification, object: clip, queue: .main, using: redraw))
            }
        }
        if let editor = inline?.textView { addSubview(editor, positioned: .above, relativeTo: outlineView) }
        if let activity { addSubview(activity, positioned: .above, relativeTo: nil) }
        outlineView?.isHidden = false
        outlineView?.needsDisplay = true
        if show { ensureScans() }
    }

    override func layout() {
        super.layout()
        repositionInlineEditor()
        outlineView?.needsDisplay = true
        updateActivity()
    }

    // MARK: OCR of image text

    /// Drops scans of an older document version (keeping unedited pages after our own edit) and resets the detected
    /// font family when another file is opened.
    private func syncScans() {
        guard let document else { return }
        if let name = model?.name, name != familyOwner { familyOwner = name; documentFamily = nil; familyTask = nil }
        let id = ObjectIdentifier(document)
        guard scanDocument != id else { return }
        if let carry = carryOver, carry.document == id {
            scans[carry.page] = nil; inkCache[carry.page] = nil; failedScans.remove(carry.page)
        } else { scans = [:]; inkCache = [:]; failedScans = [] }
        carryOver = nil
        scanning = []
        scanDocument = id
    }

    /// Pages made of images (scans, flattened designs), with an OCR text layer, or with no text at all are read with OCR.
    private func needsScan(_ index: Int) -> Bool {
        guard let page = document?.page(at: index) else { return false }
        let boxes = outlineBoxes[index] ?? []
        let media = page.bounds(for: .mediaBox)
        let area = max(1, media.width * media.height)
        return boxes.contains { $0.type == 7 } || boxes.contains { $0.type == 3 && $0.rect.width * $0.rect.height >= area * 0.15 } || !boxes.contains { $0.type == 1 }
    }

    private func ensureScans() {
        guard editingEnabled, editing?.tool == .original, let document, let model, !model.busy else { return }
        refreshBoxes(); syncScans()
        guard scanning.isEmpty else { return }
        let pages = ([currentPage].compactMap { $0 } + visiblePages).map { document.index(for: $0) }
        guard let next = pages.first(where: { $0 >= 0 && scans[$0] == nil && !failedScans.contains($0) && needsScan($0) }) else { return }
        startScan(next)
    }

    private func startScan(_ index: Int) {
        guard let document, !scanning.contains(index), let data = try? PDFToolsEngine.data(document) else { return }
        let boxes = outlineBoxes[index] ?? []
        let exclude = boxes.filter { $0.type == 1 }.map(\.rect)
        // Read the page at the resolution of its largest image, so repaired pixels line up with the original ones.
        var scale: CGFloat = 3
        if let image = boxes.filter({ $0.type == 3 && $0.pixels.width > 0 && $0.rect.width > 1 && $0.rect.height > 1 }).max(by: { $0.rect.width * $0.rect.height < $1.rect.width * $1.rect.height }) {
            scale = max(1, min(6, ((image.pixels.width * image.pixels.height) / (image.rect.width * image.rect.height)).squareRoot()))
        }
        scanning.insert(index)
        if !quietRescans.contains(index) { model?.status = "Reading text on page \(index + 1) with OCR…" }
        updateActivity()
        let id = ObjectIdentifier(document)
        Task { [weak self] in
            let result = await Task.detached(priority: .userInitiated) { Result { try PDFInkText.scan(data: data, pageIndex: index, scale: scale, exclude: exclude) } }.value
            self?.finishScan(index, document: id, result: result)
        }
    }

    private func finishScan(_ index: Int, document id: ObjectIdentifier, result: Result<PDFPageScan, Error>) {
        scanning.remove(index)
        guard let document, ObjectIdentifier(document) == id, scanDocument == id else { updateActivity(); ensureScans(); return }
        switch result {
        case .success(let scan):
            scans[index] = scan
            let lines = scan.lines.filter { !$0.coveredByText }.count
            // After our own edit the page is read again quietly, so the edit's message stays visible.
            if quietRescans.remove(index) == nil {
                model?.status = lines == 0 ? "No text was recognised on page \(index + 1)." : "\(lines) lines of text found on page \(index + 1). Click a line to edit it."
            }
            startFamilyDetection(scan)
        case .failure(let error):
            failedScans.insert(index)
            model?.status = "OCR could not read page \(index + 1). \(error.localizedDescription)"
        }
        outlineView?.needsDisplay = true
        updateActivity()
        if let pending = pendingClick, pending.page == index { pendingClick = nil; handleOriginalClick(page: index, point: pending.point, addingText: editing?.tool == .text) }
        ensureScans()
    }

    /// Detects the font family most of the document is set in, so every line is matched against it first.
    private func startFamilyDetection(_ scan: PDFPageScan) {
        guard documentFamily == nil, familyTask == nil, scan.lines.count >= 2 else { return }
        let owner = familyOwner
        let task = Task.detached(priority: .userInitiated) { PDFInkText.dominantFamily(scan, sample: 4) }
        familyTask = task
        Task { [weak self] in
            let family = await task.value
            guard let self, self.familyOwner == owner else { return }
            self.documentFamily = family
        }
    }

    private func updateActivity() {
        let text: String?
        if detecting { text = "Detecting the font…" }
        else if !scanning.isEmpty { text = pendingClick == nil ? "Reading text with OCR…" : "Reading text with OCR… the line opens when ready" }
        else { text = nil }
        guard let text, editingEnabled else { activity?.hide(); return }
        if activity == nil { let view = EditActivityView(); addSubview(view, positioned: .above, relativeTo: nil); activity = view }
        activity?.show(text, in: self)
    }

    // MARK: Inline editor

    /// Applies the Text Styles panel to the open inline editor.
    func applyInlineStyle(_ style: InlineTextStyle) {
        guard let session = inline, session.style != style else { return }
        session.style = style
        session.textView.textColor = style.nsColor
        repositionInlineEditor()
        window?.makeFirstResponder(session.textView)
    }

    /// Places the editor over the original text object, using the current zoom and scroll position.
    func beginInlineEditor(_ found: PDFOriginalObject, style: InlineTextStyle) {
        endInlineEditor()
        let textView = InlineTextField(frame: .zero)
        textView.string = found.text
        textView.isRichText = false
        textView.drawsBackground = true
        func color(_ c: [Int]) -> NSColor { NSColor(srgbRed: CGFloat(c[0]) / 255, green: CGFloat(c[1]) / 255, blue: CGFloat(c[2]) / 255, alpha: 1) }
        textView.backgroundColor = found.ocr ? color(found.background) : .white
        textView.textColor = style.nsColor
        textView.insertionPointColor = .black
        textView.isEditable = true
        textView.isSelectable = true
        textView.isVerticallyResizable = false
        textView.isHorizontallyResizable = true
        textView.allowsUndo = true
        textView.textContainerInset = .zero
        textView.textContainer?.lineFragmentPadding = 0
        textView.textContainer?.widthTracksTextView = false
        textView.textContainer?.heightTracksTextView = false
        textView.textContainer?.containerSize = NSSize(width: 100_000, height: 100_000)
        textView.wantsLayer = true
        textView.layer?.borderColor = NSColor.controlAccentColor.cgColor
        textView.layer?.borderWidth = 1.5
        let session = InlineEditSession(object: found, style: style, textView: textView)
        textView.onCommit = { [weak self] in self?.commitInlineEditor() }
        textView.onCancel = { [weak self] in self?.cancelInlineEditor() }
        textView.onChange = { [weak self] in self?.repositionInlineEditor() }
        inline = session
        clipsToBounds = true
        addSubview(textView, positioned: .above, relativeTo: nil)
        let handle = InlineMoveHandle(frame: NSRect(x: 0, y: 0, width: 22, height: 22))
        handle.onDrag = { [weak self] from, to in self?.moveInlineEditor(from: from, to: to) }
        addSubview(handle, positioned: .above, relativeTo: textView)
        moveHandle = handle
        if let activity { addSubview(activity, positioned: .above, relativeTo: nil) }
        // Follow zoom, page changes and every scroll position of the PDF's internal scroll views.
        let refresh: @Sendable (Notification) -> Void = { [weak self] _ in MainActor.assumeIsolated { self?.repositionInlineEditor() } }
        session.tokens.append(NotificationCenter.default.addObserver(forName: .PDFViewScaleChanged, object: self, queue: .main, using: refresh))
        session.tokens.append(NotificationCenter.default.addObserver(forName: .PDFViewPageChanged, object: self, queue: .main, using: refresh))
        for clip in clipViews(in: self) {
            clip.postsBoundsChangedNotifications = true
            session.tokens.append(NotificationCenter.default.addObserver(forName: NSView.boundsDidChangeNotification, object: clip, queue: .main, using: refresh))
        }
        repositionInlineEditor()
        if !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion {
            textView.alphaValue = 0; handle.alphaValue = 0
            NSAnimationContext.runAnimationGroup { context in context.duration = 0.12; textView.animator().alphaValue = 1; handle.animator().alphaValue = 1 }
        }
        window?.makeFirstResponder(textView)
        textView.selectAll(nil)
    }

    func repositionInlineEditor() {
        guard let session = inline, let page = document?.page(at: session.object.page) else { return }
        let rect = convert(session.object.bounds.offsetBy(dx: session.offset.x, dy: session.offset.y), from: page).insetBy(dx: -4, dy: -3)
        let scale = max(scaleFactor, 0.1)
        let pointSize = max(session.style.size, 1) * scale
        let font = session.style.face.nsFont(size: pointSize)
        var attributes: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: session.style.nsColor, .kern: session.style.tracking * scale]
        if session.style.underline { attributes[.underlineStyle] = NSUnderlineStyle.single.rawValue }
        if session.style.strike { attributes[.strikethroughStyle] = NSUnderlineStyle.single.rawValue }
        let textView = session.textView
        textView.font = font
        textView.typingAttributes = attributes
        if let storage = textView.textStorage, storage.length > 0 { storage.setAttributes(attributes, range: NSRange(location: 0, length: storage.length)) }
        let textWidth = ceil((textView.string as NSString).size(withAttributes: attributes).width) + 12
        textView.frame = NSRect(x: rect.minX, y: rect.minY,
                                width: max(rect.width, textWidth),
                                height: max(rect.height, font.ascender - font.descender + 6))
        moveHandle?.frame = NSRect(x: textView.frame.minX - 25, y: textView.frame.maxY - 22, width: 22, height: 22)
    }

    /// Moves the open editor (and the text it will write) by a drag on its handle.
    private func moveInlineEditor(from: CGPoint, to: CGPoint) {
        guard let session = inline, let page = document?.page(at: session.object.page) else { return }
        let a = convert(from, to: page), b = convert(to, to: page)
        session.offset.x += b.x - a.x; session.offset.y += b.y - a.y
        repositionInlineEditor()
        window?.makeFirstResponder(session.textView)
    }

    func commitInlineEditor() {
        guard let session = inline, let model, let editing else { return }
        let newText = session.textView.string
        let moved = abs(session.offset.x) > 0.01 || abs(session.offset.y) > 0.01
        if session.isNew && newText.trimmingCharacters(in: .whitespaces).isEmpty { cancelInlineEditor(); return }
        if !session.isNew && newText == session.object.text && !session.changedStyle && !moved { cancelInlineEditor(); return }
        guard !newText.isEmpty else { model.error = "Type replacement text, or press Escape to cancel."; return }
        guard !model.busy else { return }
        editing.text = newText
        editing.original = session.object
        let style = session.style
        if let annotation = session.annotation {
            // A text box annotation from an earlier version: update it in place.
            do {
                try model.checkpoint()
                editing.style(annotation)
                annotation.contents = newText
                if moved { annotation.bounds = annotation.bounds.offsetBy(dx: session.offset.x, dy: session.offset.y) }
                endInlineEditor()
                model.changed(); model.status = "Text box updated."
                window?.makeFirstResponder(self); outlineView?.needsDisplay = true
            } catch { model.error = error.localizedDescription; window?.makeFirstResponder(session.textView) }
            return
        }
        do {
            let result: PDFDocument
            let message: String
            if session.isNew {
                let origin = CGPoint(x: session.object.matrix[4] + session.offset.x, y: session.object.matrix[5] + session.offset.y)
                result = try PDFNativeEngine.addText(model.document, page: session.object.page, origin: origin, style: style, text: newText)
                message = "Text added with \(style.face.displayName) \(PDFNativeEngine.points(style.size)). Click it to edit it again."
            } else if session.object.ocr, let scan = session.scan, let analysis = session.analysis, let match = session.match {
                result = try PDFNativeEngine.replaceImageText(model.document, object: session.object, scan: scan, analysis: analysis, match: match, style: style, text: newText, alignment: editing.alignment, offset: session.offset)
                message = "Line replaced inside the image with \(style.face.displayName) \(PDFNativeEngine.points(style.size)). Check it, then Save As."
            } else {
                let keep = editing.keepOriginalFont && style.face == session.initialStyle.face
                let changed = newText != session.object.text || session.changedStyle
                (result, message) = try PDFNativeEngine.replaceText(model.document, object: session.object, style: style, keepOriginal: keep, text: newText, offset: session.offset, textChanged: changed)
            }
            endInlineEditor()
            carryOver = (ObjectIdentifier(result), session.object.page)
            if scans[session.object.page] != nil { quietRescans.insert(session.object.page) }
            model.replaceWithEdit(result, message: message)
            // SwiftUI refreshes the view later; sync now so a click that follows this commit uses the edited document.
            if document !== model.document { document = model.document }
            window?.makeFirstResponder(self)
        } catch {
            // The editor stays open so the user can correct the text; the document is unchanged.
            model.error = error.localizedDescription
            window?.makeFirstResponder(session.textView)
        }
    }

    func cancelInlineEditor() {
        guard inline != nil else { return }
        endInlineEditor()
        window?.makeFirstResponder(self)
    }

    @discardableResult
    private func endInlineEditor() -> InlineEditSession? {
        guard let session = inline else { return nil }
        inline = nil
        session.tokens.forEach { NotificationCenter.default.removeObserver($0) }
        session.textView.removeFromSuperview()
        moveHandle?.removeFromSuperview(); moveHandle = nil
        return session
    }

    private func clipViews(in view: NSView) -> [NSClipView] {
        var result: [NSClipView] = []
        for sub in view.subviews {
            if let clip = sub as? NSClipView { result.append(clip) }
            result += clipViews(in: sub)
        }
        return result
    }

    // MARK: Clicks in Edit Text

    private static let standardFonts: Set<String> = ["Helvetica","Helvetica-Bold","Helvetica-Oblique","Helvetica-BoldOblique","Times-Roman","Times-Bold","Times-Italic","Times-BoldItalic","Courier","Courier-Bold","Courier-Oblique","Courier-BoldOblique","Arial","Arial-Bold","Arial,Bold"]

    private func handleOriginalClick(page index: Int, point p: CGPoint, addingText: Bool = false, live: Bool = false) {
        guard let model, let editing, index >= 0, index < model.document.pageCount else { return }
        editing.original = nil
        editing.picture = nil; selectedScanPicture = nil; selectedImageObject = nil
        refreshBoxes(); syncScans()
        if scanning.contains(index) { pendingClick = (index, p); updateActivity(); return }
        // Pictures found in a scan's pixels (photo, logo, QR code) are selected to move, resize, replace or delete.
        if !addingText, let scan = scans[index], let picture = scan.picture(at: p), scan.line(near: p).map({ !$0.userRect.contains(p) }) ?? true {
            selectPicture(page: index, point: p, picture: picture, object: nil, live: live); return
        }
        do {
            let picked = try PDFNativeEngine.pick(model.document, page: index, point: p)
            // A separate image object (not a page-size scan): select it the same way.
            let media = model.document.page(at: index)?.bounds(for: .mediaBox) ?? .zero
            if !addingText, let found = picked, found.image, found.depth == 0, found.bounds.width * found.bounds.height < media.width * media.height * 0.6 {
                selectPicture(page: index, point: p, picture: nil, object: found, live: live); return
            }
            if let found = picked, !found.image, !found.invisible, !found.text.isEmpty {
                // Text an earlier version drew over image text (a standard font over a page-size image): repair the
                // image line underneath instead, and remove that overlay with the edit.
                // Recognised by a standard font, over a page-size image, on a page that has an OCR text layer.
                let media = model.document.page(at: index)?.bounds(for: .mediaBox) ?? .zero
                let boxes = outlineBoxes[index] ?? []
                let overImage = boxes.contains { $0.type == 3 && $0.rect.width * $0.rect.height >= media.width * media.height * 0.15 && $0.rect.intersects(found.bounds) }
                if overImage && found.depth == 0 && boxes.contains(where: { $0.type == 7 }) && Self.standardFonts.contains(PDFNativeEngine.fontLabel(found.pdfFontName)) {
                    // Remove that overlay first (its own undo step), read the clean line again, then open it.
                    let result = try PDFNativeEngine.transform(model.document, object: found, x: 0, y: 0, scale: 1, degrees: 0, remove: true)
                    carryOver = (ObjectIdentifier(result), index)
                    quietRescans.insert(index)
                    model.replaceWithEdit(result, message: "Removed “\(found.text.trimmingCharacters(in: .whitespaces))”, which an earlier version drew over the image. Reading the original line…")
                    if document !== model.document { document = model.document }
                    refreshBoxes(); syncScans()
                    pendingClick = (index, p); startScan(index)
                    return
                }
                beginVectorEditor(found)
                return
            }
            if addingText { beginNewText(page: index, point: p); return }
            if let scan = scans[index] {
                if let line = scan.line(near: p) { openImageLine(line, page: index, removing: []) }
                else { model.status = "No recognised text here. Click a line of text to edit it." }
                return
            }
            if !failedScans.contains(index), picked?.image == true || picked?.invisible == true || needsScan(index) {
                pendingClick = (index, p); startScan(index); return
            }
            // Empty area: behave like Acrobat and simply deselect, with no alert.
            model.status = "Click a line of text to edit it."
        } catch { model.error = error.localizedDescription }
    }

    /// Add Text: an empty editor at the click; Enter writes real PDF text there.
    private func beginNewText(page index: Int, point p: CGPoint) {
        guard let editing else { return }
        let size = max(4, editing.size)
        let baseline = CGPoint(x: p.x, y: p.y - size * 0.35)
        var object = PDFOriginalObject(page: index, index: -1, image: false, bounds: CGRect(x: p.x, y: baseline.y - size * 0.25, width: size * 6, height: size * 1.25), text: "", size: size)
        object.matrix = [1, 0, 0, 1, baseline.x, baseline.y]
        editing.original = nil; editing.detectedFont = ""
        beginInlineEditor(object, style: editing.inlineStyle)
        inline?.isNew = true
        model?.status = "Type the new text. Enter adds it to the page, Esc cancels. Drag the ✥ handle to move it."
    }

    /// A text box annotation from an earlier version, edited in place.
    private func beginAnnotationEditor(_ annotation: PDFAnnotation, page index: Int) {
        guard let editing else { return }
        let object = PDFOriginalObject(page: index, index: -1, image: false, bounds: annotation.bounds, text: annotation.contents ?? "", size: Double(annotation.font?.pointSize ?? CGFloat(editing.size)))
        editing.text = object.text; editing.size = object.size
        if let font = annotation.font { editing.choose(FontFace(postScriptName: font.fontName)) }
        if let color = annotation.fontColor { editing.color = Color(nsColor: color) }
        beginInlineEditor(object, style: editing.inlineStyle)
        inline?.annotation = annotation
    }

    /// Selects a picture; with a live mouse press, dragging then moves it or resizes it from a corner.
    private func selectPicture(page index: Int, point p: CGPoint, picture: ScanPicture?, object: PDFOriginalObject?, live: Bool) {
        guard let editing else { return }
        let rect = picture?.userRect ?? object?.bounds ?? .zero
        editing.original = object
        editing.picture = PictureSelection(page: index, rect: rect, scanned: picture != nil)
        selectedScanPicture = picture; selectedImageObject = object
        if live {
            let tolerance = 9 / max(scaleFactor, 0.1)
            let corners = [CGPoint(x: rect.minX, y: rect.minY), CGPoint(x: rect.maxX, y: rect.minY), CGPoint(x: rect.minX, y: rect.maxY), CGPoint(x: rect.maxX, y: rect.maxY)]
            let corner = corners.firstIndex { hypot($0.x - p.x, $0.y - p.y) <= tolerance }
            var preview: CGImage?
            if let picture, let scan = scans[index] { preview = PDFInkText.pictureImage(scan: scan, picture: picture) }
            pictureDrag = PictureDrag(page: index, original: rect, current: rect, image: preview, mode: corner.map { $0 + 1 } ?? 0, start: p)
        }
        model?.status = "Picture selected. Drag to move it, drag a corner to resize, press Delete to remove it, or use Replace… in the panel."
        setObjectOutlines(showsObjectBoxes)
        outlineView?.needsDisplay = true
        window?.makeFirstResponder(self)
    }

    /// Writes a picture edit: moved or resized (`target`), replaced (`replacement`) or removed (`delete`).
    private func commitPicture(target: CGRect?, replacement: CGImage?, delete: Bool) {
        guard let model, let editing, let selection = editing.picture, !model.busy else { return }
        do {
            let result: PDFDocument
            if selection.scanned, let picture = selectedScanPicture, let scan = scans[selection.page] {
                let made = try PDFInkText.picturePatches(scan: scan, picture: picture, target: delete ? nil : (replacement == nil ? target : nil), replacement: delete ? nil : replacement)
                result = try PDFNativeEngine.placePages(model.document, page: selection.page, patch: made.data, matrices: made.matrices)
            } else if let object = selectedImageObject {
                if delete { result = try PDFNativeEngine.transform(model.document, object: object, x: 0, y: 0, scale: 1, degrees: 0, remove: true) }
                else if let replacement { result = try PDFNativeEngine.insertImage(model.document, page: selection.page, replacing: object.index, image: replacement) }
                else if let target {
                    result = try PDFNativeEngine.transform(model.document, object: object, x: target.midX - object.bounds.midX, y: target.midY - object.bounds.midY, scale: target.width / max(1, object.bounds.width), degrees: 0)
                } else { return }
            } else { return }
            carryOver = (ObjectIdentifier(result), selection.page)
            if scans[selection.page] != nil { quietRescans.insert(selection.page) }
            model.replaceWithEdit(result, message: delete ? "Picture removed; its area was filled with the background around it." : replacement != nil ? "Picture replaced. Check it, then Save As." : "Picture moved. Check it, then Save As.")
            if document !== model.document { document = model.document }
            editing.picture = nil; editing.original = nil; selectedScanPicture = nil; selectedImageObject = nil
            outlineView?.needsDisplay = true
        } catch { model.error = error.localizedDescription }
    }
    func deleteSelectedPicture() { commitPicture(target: nil, replacement: nil, delete: true) }
    func replaceSelectedPicture(with image: CGImage) { commitPicture(target: nil, replacement: image, delete: false) }

    // MARK: Text marks (highlight, underline, strikethrough)

    /// A text mark covering `rects` (one per text line) on one page, with QuadPoints so every PDF reader draws it on the text.
    static func markAnnotation(_ type: PDFAnnotationSubtype, rects: [CGRect], color: NSColor) -> PDFAnnotation? {
        guard var union = rects.first else { return nil }
        for r in rects.dropFirst() { union = union.union(r) }
        let annotation = PDFAnnotation(bounds: union, forType: type, withProperties: nil)
        var quads: [NSValue] = []
        for r in rects {
            let x0 = r.minX - union.minX, x1 = r.maxX - union.minX, y0 = r.minY - union.minY, y1 = r.maxY - union.minY
            quads += [NSValue(point: NSPoint(x: x0, y: y1)), NSValue(point: NSPoint(x: x1, y: y1)), NSValue(point: NSPoint(x: x0, y: y0)), NSValue(point: NSPoint(x: x1, y: y0))]
        }
        annotation.quadrilateralPoints = quads
        annotation.color = color
        annotation.userName = "WizLab"
        return annotation
    }

    /// Marks the selected text (any number of lines and pages). Returns false when no text is selected.
    @discardableResult
    func markCurrentSelection() -> Bool {
        guard let selection = currentSelection, !(selection.string ?? "").trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return false }
        var byPage: [(PDFPage, [CGRect])] = []
        for line in selection.selectionsByLine() {
            for page in line.pages {
                let r = line.bounds(for: page)
                guard r.width > 0.5, r.height > 0.5 else { continue }
                if let i = byPage.firstIndex(where: { $0.0 === page }) { byPage[i].1.append(r) } else { byPage.append((page, [r])) }
            }
        }
        guard !byPage.isEmpty else { return false }
        addMarks(byPage)
        clearSelection()
        return true
    }

    private func addMarks(_ marks: [(PDFPage, [CGRect])]) {
        guard let model, let editing else { return }
        let color = NSColor(editing.markStyle == 0 ? editing.highlightColor : editing.annotationColor)
        do {
            try model.checkpoint()
            for (page, rects) in marks { if let annotation = Self.markAnnotation(editing.markType, rects: rects, color: color) { page.addAnnotation(annotation) } }
            editing.selected = nil
            model.changed()
            model.status = editing.markStyle == 0 ? "Highlighted. Use Select to change its colour or delete it." : "Text marked. Use Select to change its colour or delete it."
            outlineView?.needsDisplay = true
        } catch { model.error = error.localizedDescription }
    }

    /// Ends a highlight drag: marks the selected text, or the dragged area on pages without text (scans).
    private func finishHighlight() {
        guard let page = highlightPage else { return }
        highlightPage = nil
        if markCurrentSelection() { return }
        guard let a = highlightStart, let b = highlightEnd, abs(a.x - b.x) >= 6, abs(a.y - b.y) >= 4 else { return }
        addMarks([(page, [CGRect(x: min(a.x, b.x), y: min(a.y, b.y), width: abs(a.x - b.x), height: abs(a.y - b.y))])])
    }

    override func keyDown(with event: NSEvent) {
        if event.keyCode == 51 || event.keyCode == 117, inline == nil, editingEnabled, let editing, let model {
            if editing.picture != nil { deleteSelectedPicture(); return }
            if let annotation = editing.selected, let page = annotation.page {
                do { try model.checkpoint(); page.removeAnnotation(annotation); editing.selected = nil; model.changed(); outlineView?.needsDisplay = true } catch { model.error = error.localizedDescription }
                return
            }
        }
        super.keyDown(with: event)
    }

    /// Original PDF text: the editor starts with the PDF's own size and colour, previewed with the matching local font.
    private func beginVectorEditor(_ found: PDFOriginalObject) {
        guard let editing else { return }
        let lower = found.pdfFontName.lowercased()
        let bold = found.fontWeight >= 600 || found.fontFlags & (1 << 18) != 0 || lower.contains("bold") || lower.contains("black") || lower.contains("heavy")
        let italic = found.italicAngle != 0 || found.fontFlags & 64 != 0 || lower.contains("italic") || lower.contains("oblique")
        let resolved = LocalFonts.resolve(pdfName: found.pdfFontName, bold: bold, italic: italic, serif: found.fontFlags & 2 != 0, fixed: found.fontFlags & 1 != 0)
        editing.text = found.text; editing.size = (min(400, max(1, found.size)) * 100).rounded() / 100
        editing.offsetX = 0; editing.offsetY = 0; editing.scale = 1; editing.rotation = 0
        editing.choose(resolved.face)
        editing.tracking = 0; editing.underline = false; editing.strike = false
        editing.color = Color(nsColor: NSColor(srgbRed: CGFloat(found.color[0]) / 255, green: CGFloat(found.color[1]) / 255, blue: CGFloat(found.color[2]) / 255, alpha: CGFloat(max(1, found.alpha)) / 255))
        editing.keepOriginalFont = true
        let shown = PDFNativeEngine.fontLabel(found.pdfFontName)
        editing.detectedFont = found.pdfFontName.isEmpty ? "PDF font" : resolved.exact ? "\(shown) · PDF font, installed on this Mac" : "\(shown) · PDF font. Not installed; the preview uses \(resolved.face.displayName)."
        editing.original = found
        beginInlineEditor(found, style: editing.inlineStyle)
    }

    /// Image text: detect the line's font (in the background, with a progress message), then open the editor.
    private func openImageLine(_ line: OCRTextLine, page index: Int, removing: [Int]) {
        guard let scan = scans[index] else { return }
        if let cached = inkCache[index]?[line.id] { presentImageLine(line, page: index, scan: scan, analysis: cached.0, match: cached.1, removing: removing); return }
        detecting = true; updateActivity()
        model?.status = "Detecting the font of “\(line.text.prefix(40))”…"
        let familyTask = self.familyTask, known = documentFamily
        Task { [weak self] in
            var family = known
            if family == nil, let familyTask { family = await familyTask.value }
            let hint = family
            let result = await Task.detached(priority: .userInitiated) { () -> (InkAnalysis, InkFontMatch)? in
                guard let analysis = PDFInkText.analyze(line, in: scan), let match = PDFInkText.matchFont(analysis, text: line.text, scan: scan, estimate: hint) else { return nil }
                return (analysis, match)
            }.value
            guard let self else { return }
            self.detecting = false; self.updateActivity()
            if self.documentFamily == nil { self.documentFamily = family }
            guard self.scans[index] === scan else { return }
            guard let (analysis, match) = result else { self.model?.status = "This line is too faint or too small to edit."; return }
            self.inkCache[index, default: [:]][line.id] = (analysis, match)
            self.presentImageLine(line, page: index, scan: scan, analysis: analysis, match: match, removing: removing)
        }
    }

    private func presentImageLine(_ line: OCRTextLine, page index: Int, scan: PDFPageScan, analysis: InkAnalysis, match: InkFontMatch, removing: [Int]) {
        guard let editing, inline == nil else { return }
        var object = PDFOriginalObject(page: index, index: -1, image: false, bounds: line.userRect, text: line.text, size: Double(match.sizePx / scan.scale))
        object.ocr = true; object.background = analysis.backgroundColor; object.textColor = analysis.inkColor
        object.lineID = line.id; object.removePath = removing
        let size = (Double(match.sizePx / scan.scale) * 100).rounded() / 100
        editing.text = line.text; editing.size = size
        editing.offsetX = 0; editing.offsetY = 0; editing.scale = 1; editing.rotation = 0
        editing.choose(match.face)
        editing.tracking = (Double(match.trackingPx / scan.scale) * 100).rounded() / 100
        editing.underline = false; editing.strike = false
        let ink = analysis.inkColor
        editing.color = Color(nsColor: NSColor(srgbRed: CGFloat(ink[0]) / 255, green: CGFloat(ink[1]) / 255, blue: CGFloat(ink[2]) / 255, alpha: 1))
        editing.keepOriginalFont = false
        editing.alignment = scan.alignment(of: line)
        editing.detectedFont = "\(match.face.displayName) · detected from the image"
        editing.original = object
        beginInlineEditor(object, style: editing.inlineStyle)
        inline?.scan = scan; inline?.analysis = analysis; inline?.match = match
        model?.status = "Detected \(match.face.displayName), \(PDFNativeEngine.points(size)). Type to replace the line; Enter applies."
    }

    var editing: PDFEditState?
    var editingEnabled = false
    private var start: CGPoint?
    private var pageAtStart: PDFPage?
    private var original: CGRect?
    private var resizing = false
    private var points: [CGPoint] = []
    private var checkpointed = false
    override func mouseDown(with event: NSEvent) {
        // A click outside the inline editor commits it first, like Acrobat. If the commit fails, keep the editor open.
        if inline != nil { commitInlineEditor(); if inline != nil { return } }
        guard editingEnabled, let model, !model.busy, let editing else { super.mouseDown(with: event); return }
        let location = convert(event.locationInWindow, from: nil)
        guard let page = page(for: location, nearest: false) else { return }
        let p = convert(location, to: page)
        if editing.tool == .original || editing.tool == .text {
            let pageIndex = model.document.index(for: page)
            guard pageIndex >= 0, pageIndex < model.document.pageCount, !detecting else { return }
            window?.makeFirstResponder(self)
            handleOriginalClick(page: pageIndex, point: p, addingText: editing.tool == .text, live: true)
            return
        }
        if editing.tool == .highlight {
            // Drag across text: PDFView selects it, and the selection becomes a highlight when the mouse is released.
            highlightPage = page; highlightStart = p; highlightEnd = p
            super.mouseDown(with: event)
            if NSEvent.pressedMouseButtons & 1 == 0 {
                // PDFView tracked the whole drag itself: take the end point from where the mouse is now.
                if let window { highlightEnd = convert(convert(window.convertPoint(fromScreen: NSEvent.mouseLocation), from: nil), to: page) }
                finishHighlight()
            }
            return
        }
        if editing.tool == .select {
            if let annotation = page.annotations.reversed().first(where: { $0.bounds.contains(p) && $0.userName == "WizLab" }) {
                if event.clickCount >= 2, annotation.type == "FreeText" { editing.selected = annotation; beginAnnotationEditor(annotation, page: model.document.index(for: page)); return }
                window?.makeFirstResponder(self)
                defer { setObjectOutlines(showsObjectBoxes); outlineView?.needsDisplay = true }
                editing.selected = annotation; editing.text = annotation.contents ?? ""; editing.size = annotation.font.map { Double($0.pointSize) } ?? editing.size
                if PDFEditState.isTextMark(annotation) { return }
                start = p; pageAtStart = page; original = annotation.bounds; checkpointed = false
                resizing = hypot(p.x - annotation.bounds.maxX, p.y - annotation.bounds.minY) < 14 / max(scaleFactor, 0.1)
                return
            }
            editing.selected = nil; outlineView?.needsDisplay = true; super.mouseDown(with: event); return
        }
        start = p; pageAtStart = page; points = [p]; checkpointed = false
    }
    override func mouseDragged(with event: NSEvent) {
        if editing?.tool == .highlight, let page = highlightPage {
            highlightEnd = convert(convert(event.locationInWindow, from: nil), to: page)
            super.mouseDragged(with: event)
            return
        }
        if var drag = pictureDrag, let page = document?.page(at: drag.page) {
            let point = convert(convert(event.locationInWindow, from: nil), to: page)
            let r = drag.original
            if drag.mode == 0 { drag.current = r.offsetBy(dx: point.x - drag.start.x, dy: point.y - drag.start.y) }
            else {
                // Resize from the dragged corner; the opposite corner stays put and proportions are kept.
                let anchor = CGPoint(x: drag.mode == 1 || drag.mode == 3 ? r.maxX : r.minX, y: drag.mode <= 2 ? r.maxY : r.minY)
                let k = max(0.05, max(abs(point.x - anchor.x) / max(1, r.width), abs(point.y - anchor.y) / max(1, r.height)))
                let w = r.width * k, h = r.height * k
                drag.current = CGRect(x: point.x < anchor.x ? anchor.x - w : anchor.x, y: point.y < anchor.y ? anchor.y - h : anchor.y, width: w, height: h)
            }
            pictureDrag = drag; outlineView?.needsDisplay = true
            return
        }
        guard let start, let page = pageAtStart, let editing, let model, !model.busy else { super.mouseDragged(with: event); return }
        let point = convert(convert(event.locationInWindow, from: nil), to: page)
        if editing.tool == .select, let a = editing.selected, let original {
            if !checkpointed { do { try model.checkpoint(); checkpointed = true } catch { model.error = error.localizedDescription; return } }
            if resizing { a.bounds = CGRect(x: original.minX, y: min(point.y, original.maxY - 12), width: max(12, point.x - original.minX), height: max(12, original.maxY - point.y)) }
            else { a.bounds = original.offsetBy(dx: point.x - start.x, dy: point.y - start.y) }
            needsDisplay = true
        } else { points.append(point) }
    }
    override func mouseUp(with event: NSEvent) {
        if editing?.tool == .highlight, let page = highlightPage {
            highlightEnd = convert(convert(event.locationInWindow, from: nil), to: page)
            super.mouseUp(with: event)
            finishHighlight()
            return
        }
        if let drag = pictureDrag {
            pictureDrag = nil
            let changed = hypot(drag.current.midX - drag.original.midX, drag.current.midY - drag.original.midY) > 1 || abs(drag.current.width - drag.original.width) > 1
            if changed { commitPicture(target: drag.current, replacement: nil, delete: false) } else { outlineView?.needsDisplay = true }
            return
        }
        defer { start = nil; pageAtStart = nil; original = nil; points = [] }
        guard let start, let page = pageAtStart, let editing, let model else { super.mouseUp(with: event); return }
        if editing.tool == .select { if checkpointed { model.changed() }; return }
        do {
            try model.checkpoint()
            let end = convert(convert(event.locationInWindow, from: nil), to: page)
            var bounds = CGRect(x: min(start.x,end.x), y: min(start.y,end.y), width: abs(end.x-start.x), height: abs(end.y-start.y))
            if bounds.width < 12 || bounds.height < 12 { bounds = CGRect(x:start.x,y:start.y-40,width:180,height:50) }
            let a: PDFAnnotation
            switch editing.tool {
            case .text: a = PDFAnnotation(bounds:bounds,forType:.freeText,withProperties:nil)
            case .note: a = PDFAnnotation(bounds:CGRect(x:start.x,y:start.y-24,width:24,height:24),forType:.text,withProperties:nil); a.contents = ""; a.iconType = .comment
            case .rectangle: a = PDFAnnotation(bounds:bounds,forType:.square,withProperties:nil)
            case .ellipse: a = PDFAnnotation(bounds:bounds,forType:.circle,withProperties:nil)
            case .arrow:
                a = PDFAnnotation(bounds:bounds,forType:.line,withProperties:nil); a.startPoint = CGPoint(x:start.x-bounds.minX,y:start.y-bounds.minY); a.endPoint = CGPoint(x:end.x-bounds.minX,y:end.y-bounds.minY); a.endLineStyle = .openArrow
            case .pen:
                points.append(end)
                let xs=points.map(\.x), ys=points.map(\.y)
                bounds=CGRect(x:(xs.min() ?? 0)-3,y:(ys.min() ?? 0)-3,width:max(6,(xs.max() ?? 0)-(xs.min() ?? 0)+6),height:max(6,(ys.max() ?? 0)-(ys.min() ?? 0)+6))
                a = PDFAnnotation(bounds:bounds,forType:.ink,withProperties:nil)
                let path=NSBezierPath();path.move(to:CGPoint(x:points[0].x-bounds.minX,y:points[0].y-bounds.minY))
                for p in points.dropFirst() { path.line(to:CGPoint(x:p.x-bounds.minX,y:p.y-bounds.minY)) };a.add(path)
            case .select, .original, .highlight: return
            }
            a.userName="WizLab"
            if editing.tool == .text { let border=PDFBorder();border.lineWidth=2;a.border=border;editing.style(a) } else { editing.styleMark(a) }
            page.addAnnotation(a)
            // Comments and shapes stay selected (type the comment, or drag to adjust); drawing continues stroke after stroke.
            editing.selected = editing.tool == .pen ? nil : a
            model.changed()
            setObjectOutlines(showsObjectBoxes); outlineView?.needsDisplay = true
            model.status = editing.tool == .note ? "Comment added. Type it in the panel on the right." : "Annotation added. Save As keeps the original."
        } catch { model.error=error.localizedDescription }
    }
}

struct PDFICStamp {
    var purpose = "UNTUK KEGUNAAN PERMOHONAN SAHAJA"
    var recipient = ""
    var date = ""
    var x: Double = 0.5
    var y: Double = 0.5
    var angle: Double = -25
    var size: Double = 18
    var opacity: Double = 0.65
    var color = NSColor.systemRed
    var flatten = false
    var text: String { [purpose,recipient,date].filter{!$0.trimmingCharacters(in:.whitespacesAndNewlines).isEmpty}.joined(separator:" · ") }
}
enum PDFEditEngine {
    static func stamp(_ document: PDFDocument, indices: [Int], settings: PDFICStamp) throws -> PDFDocument {
        guard let copy=PDFDocument(data:try PDFToolsEngine.data(document)) else { throw CompressionEngine.failure("Cannot copy PDF.") }
        for i in indices {
            guard let page=copy.page(at:i) else { continue }
            let b=page.bounds(for:.mediaBox)
            guard b.width > 0, b.height > 0, b.width*b.height*4 <= 60_000_000 else { throw CompressionEngine.failure("This page is too large for watermark preview.") }
            let data=NSMutableData();guard let consumer=CGDataConsumer(data:data) else { throw CompressionEngine.failure("Cannot prepare watermark.") }
            var box=CGRect(origin:.zero,size:b.size)
            guard let context=CGContext(consumer:consumer,mediaBox:&box,nil) else { throw CompressionEngine.failure("Cannot prepare watermark.") }
            context.beginPDFPage(nil)
            context.saveGState();context.translateBy(x:-b.minX,y:-b.minY);page.draw(with:.mediaBox,to:context);context.restoreGState()
            context.saveGState();context.translateBy(x:b.width*settings.x,y:b.height*settings.y);context.rotate(by:settings.angle * .pi / 180)
            let width=b.width*0.78
            context.setStrokeColor(settings.color.withAlphaComponent(settings.opacity).cgColor);context.setLineWidth(2)
            for y in [-settings.size*1.1,settings.size*1.6] { context.move(to:CGPoint(x:-width/2,y:y));context.addLine(to:CGPoint(x:width/2,y:y));context.strokePath() }
            NSGraphicsContext.saveGraphicsState();NSGraphicsContext.current=NSGraphicsContext(cgContext:context,flipped:false)
            (settings.text as NSString).draw(in:CGRect(x:-width/2,y:-settings.size*0.6,width:width,height:settings.size*2),withAttributes:[.font:NSFont.boldSystemFont(ofSize:settings.size),.foregroundColor:settings.color.withAlphaComponent(settings.opacity),.paragraphStyle: { let p=NSMutableParagraphStyle();p.alignment = .center;return p }()])
            NSGraphicsContext.restoreGraphicsState();context.restoreGState();context.endPDFPage();context.closePDF()
            guard let renderedDocument=PDFDocument(data:data as Data),let rendered=renderedDocument.page(at:0) else { throw CompressionEngine.failure("Watermark render failed.") }
            defer {withExtendedLifetime(renderedDocument) {}}
            rendered.rotation=page.rotation
            let result: PDFPage
            if settings.flatten {
                let image=rendered.thumbnail(of:NSSize(width:b.width*2,height:b.height*2),for:.mediaBox)
                guard let raster=PDFPage(image:image) else { throw CompressionEngine.failure("Flatten failed.") };raster.setBounds(box,for:.mediaBox);result=raster
            } else { result=rendered }
            copy.removePage(at:i);copy.insert(result,at:i)
        }
        return copy
    }
    static func redact(_ document:PDFDocument,areas:[(Int,CGRect)])throws->PDFDocument {
        guard let copy=PDFDocument(data:try PDFToolsEngine.data(document)) else{throw CompressionEngine.failure("Cannot copy PDF.")}
        for (i,rect) in areas {
            guard let page=copy.page(at:i) else{continue}
            let mark=PDFAnnotation(bounds:rect.insetBy(dx:-1,dy:-1),forType:.square,withProperties:nil);mark.color = .black;mark.interiorColor = .black;page.addAnnotation(mark)
        }
        let result=PDFDocument()
        for i in 0..<copy.pageCount {
            guard let page=copy.page(at:i) else{continue}
            let b=page.bounds(for:.mediaBox)
            guard b.width*b.height*4<60_000_000 else{throw CompressionEngine.failure("Page too large for safe raster redaction.")}
            let image=page.thumbnail(of:NSSize(width:b.width*2,height:b.height*2),for:.mediaBox)
            let rotated=abs(page.rotation)%180 == 90
            let size=rotated ? NSSize(width:b.height,height:b.width):b.size
            image.size=size
            guard let raster=PDFPage(image:image) else{throw CompressionEngine.failure("Redaction failed.")}
            raster.setBounds(CGRect(origin:.zero,size:size),for:.mediaBox);result.insert(raster,at:result.pageCount)
        }
        guard result.pageCount==document.pageCount else{throw CompressionEngine.failure("Redaction page count mismatch.")};return result
    }
    static func recognize(_ page: PDFPage) throws -> String {
        let image=page.thumbnail(of:NSSize(width:1800,height:2400),for:.mediaBox)
        guard let cg=image.cgImage(forProposedRect:nil,context:nil,hints:nil) else { throw CompressionEngine.failure("Cannot render this page for OCR.") }
        let request=VNRecognizeTextRequest();request.recognitionLevel = .accurate;request.usesLanguageCorrection = true
        try VNImageRequestHandler(cgImage:cg).perform([request])
        return (request.results ?? []).compactMap{$0.topCandidates(1).first?.string}.joined(separator:"\n")
    }
}

extension PDFWorkspaceModel {
    func replaceWithEdit(_ result: PDFDocument, message: String) {
        guard !busy else { return }
        do { try checkpoint();document=result;changed();status=message } catch { self.error=error.localizedDescription }
    }
}


@_silgen_name("wiz_pdf_init") private func nativeInit(_ path:UnsafePointer<CChar>)->Int32
@_silgen_name("wiz_pdf_features") private func nativeFeatures()->Int32
@_silgen_name("wiz_pdf_pick2") private func nativePick(_ input:UnsafePointer<CChar>,_ page:Int32,_ x:Double,_ y:Double,_ values:UnsafeMutablePointer<Double>,_ text:UnsafeMutablePointer<UInt16>,_ capacity:Int32,_ font:UnsafeMutablePointer<CChar>,_ fontCapacity:Int32)->Int32
@_silgen_name("wiz_pdf_text") private func nativeText(_ input:UnsafePointer<CChar>,_ output:UnsafePointer<CChar>,_ page:Int32,_ index:Int32,_ text:UnsafePointer<UInt16>,_ font:UnsafePointer<CChar>,_ size:Float,_ red:Int32,_ green:Int32,_ blue:Int32)->Int32
@_silgen_name("wiz_pdf_settext") private func nativeSetText(_ input:UnsafePointer<CChar>,_ output:UnsafePointer<CChar>,_ page:Int32,_ depth:Int32,_ i0:Int32,_ i1:Int32,_ i2:Int32,_ i3:Int32,_ text:UnsafePointer<UInt16>,_ sizeFactor:Double,_ setColor:Int32,_ red:Int32,_ green:Int32,_ blue:Int32,_ alpha:Int32,_ box:UnsafeMutablePointer<Double>?)->Int32
@_silgen_name("wiz_pdf_pick_line") private func nativePickLine(_ input:UnsafePointer<CChar>,_ page:Int32,_ x:Double,_ y:Double,_ values:UnsafeMutablePointer<Double>,_ text:UnsafeMutablePointer<UInt16>,_ capacity:Int32,_ font:UnsafeMutablePointer<CChar>,_ fontCapacity:Int32,_ group:UnsafeMutablePointer<Int32>,_ groupCapacity:Int32)->Int32
@_silgen_name("wiz_pdf_settext_group") private func nativeSetTextGroup(_ input:UnsafePointer<CChar>,_ output:UnsafePointer<CChar>,_ page:Int32,_ indices:UnsafePointer<Int32>,_ count:Int32,_ first:Int32,_ text:UnsafePointer<UInt16>,_ sizeFactor:Double,_ setColor:Int32,_ red:Int32,_ green:Int32,_ blue:Int32,_ alpha:Int32,_ box:UnsafeMutablePointer<Double>?)->Int32
@_silgen_name("wiz_pdf_place_group") private func nativePlaceGroup(_ input:UnsafePointer<CChar>,_ output:UnsafePointer<CChar>,_ page:Int32,_ indices:UnsafePointer<Int32>,_ count:Int32,_ patch:UnsafeRawPointer,_ length:Int32,_ a:Double,_ b:Double,_ c:Double,_ d:Double,_ e:Double,_ f:Double)->Int32
@_silgen_name("wiz_pdf_transform_group") private func nativeTransformGroup(_ input:UnsafePointer<CChar>,_ output:UnsafePointer<CChar>,_ page:Int32,_ indices:UnsafePointer<Int32>,_ count:Int32,_ x:Double,_ y:Double,_ scale:Double,_ degrees:Double,_ remove:Int32)->Int32
@_silgen_name("wiz_pdf_explode") private func nativeExplode(_ input:UnsafePointer<CChar>,_ output:UnsafePointer<CChar>,_ page:Int32,_ depth:Int32,_ i0:Int32,_ i1:Int32,_ i2:Int32,_ i3:Int32,_ newIndex:UnsafeMutablePointer<Int32>)->Int32
@_silgen_name("wiz_pdf_place_pages") private func nativePlacePages(_ input:UnsafePointer<CChar>,_ output:UnsafePointer<CChar>,_ page:Int32,_ patch:UnsafeRawPointer,_ length:Int32,_ matrices:UnsafePointer<Double>,_ count:Int32)->Int32
@_silgen_name("wiz_pdf_place") private func nativePlace(_ input:UnsafePointer<CChar>,_ output:UnsafePointer<CChar>,_ page:Int32,_ removeDepth:Int32,_ r0:Int32,_ r1:Int32,_ r2:Int32,_ r3:Int32,_ patch:UnsafeRawPointer,_ length:Int32,_ a:Double,_ b:Double,_ c:Double,_ d:Double,_ e:Double,_ f:Double,_ cl:Double,_ cb:Double,_ cr:Double,_ ct:Double)->Int32
@_silgen_name("wiz_pdf_transform") private func nativeTransform(_ input:UnsafePointer<CChar>,_ output:UnsafePointer<CChar>,_ page:Int32,_ index:Int32,_ x:Double,_ y:Double,_ scale:Double,_ degrees:Double,_ remove:Int32)->Int32
@_silgen_name("wiz_pdf_image") private func nativeImage(_ input:UnsafePointer<CChar>,_ output:UnsafePointer<CChar>,_ page:Int32,_ index:Int32,_ pixels:UnsafeMutableRawPointer,_ width:Int32,_ height:Int32)->Int32
@_silgen_name("wiz_pdf_boxes") private func nativeBoxes(_ input:UnsafePointer<CChar>,_ values:UnsafeMutablePointer<Double>,_ capacity:Int32)->Int32
struct PDFOriginalObject {
    /// `index` is the top-level object index; nested objects inside form XObjects also carry their full `path`.
    let page:Int;let index:Int;let image:Bool;let bounds:CGRect;let text:String;let size:Double
    /// True for text read with OCR from pixels: commit repairs the image line and draws the new text into it.
    var ocr = false
    var background: [Int] = [255,255,255]
    var textColor: [Int] = [0,0,0]
    var depth = 0
    var path: [Int] = []
    var color: [Int] = [0,0,0]
    var alpha = 255
    /// Page-space text matrix (a b c d e f); e,f is where the baseline starts.
    var matrix: [Double] = [1,0,0,1,0,0]
    var pdfFontName = ""
    var fontFlags = 0
    var fontWeight = 0
    var italicAngle = 0
    var embedded = false
    var invisible = false
    /// Nested in a form XObject that holds only text (an earlier WizLab replacement): the whole form is replaced.
    var onlyTextForm = false
    var lineID: Int?
    /// Object removed together with an image-text edit (text an earlier version drew over the image).
    var removePath: [Int] = []
    /// A line stored as many text objects (one per letter or word): their indices in the container. `index` is the leftmost.
    var group: [Int] = []
    /// Where it was picked (PDF user space); used to find the line again after its form is opened up.
    var point: CGPoint = .zero
}
@MainActor enum PDFNativeEngine {
    static func prepare() throws {
        #if TESTING
        let path="/Users/adzim/Documents/Codex/2026-10-21/de/work/pdfium-runtime/pypdfium2_raw/libpdfium.dylib"
        #else
        let path=Bundle.main.bundleURL.appendingPathComponent("Contents/Frameworks/libpdfium.dylib").path
        #endif
        guard nativeInit(path) == 1 else {throw CompressionEngine.failure("The local PDF editing engine is unavailable.")}
    }
    /// Bit 1 original-font editing, 2 nested forms, 4 local-font patches, 8 removal inside forms.
    static var features: Int32 { (try? prepare()) == nil ? 0 : nativeFeatures() }
    static func session<T>(_ document:PDFDocument,_ operation:(String,String)throws->T) throws ->T {
        try prepare()
        let directory=FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at:directory,withIntermediateDirectories:true,attributes:[.posixPermissions:0o700])
        defer {try? FileManager.default.removeItem(at:directory)}
        let input=directory.appendingPathComponent("input.pdf"),output=directory.appendingPathComponent("output.pdf")
        try PDFToolsEngine.data(document).write(to:input)
        return try operation(input.path,output.path)
    }
    static func points(_ size: Double) -> String { "\(size.formatted(.number.precision(.fractionLength(0...1)))) pt" }
    /// "ABCDEF+Calibri-Bold" -> "Calibri-Bold".
    static func fontLabel(_ name: String) -> String {
        if name.count > 7, name[name.index(name.startIndex, offsetBy: 6)] == "+", name.prefix(6).allSatisfy({ $0.isUppercase }) { return String(name.dropFirst(7)) }
        return name
    }
    static func pick(_ document:PDFDocument,page:Int,point:CGPoint)throws->PDFOriginalObject? {
        try session(document) {input,_ in
            var v=[Double](repeating:0,count:32),text=[UInt16](repeating:0,count:32768),font=[CChar](repeating:0,count:256),group=[Int32](repeating:0,count:4096)
            // A whole line is picked even when the PDF stores every letter as its own text object.
            guard nativePickLine(input,Int32(page),point.x,point.y,&v,&text,Int32(text.count),&font,Int32(font.count),&group,Int32(group.count)) == 1 else{return nil}
            let depth=max(0,min(3,Int(v[0])))
            let bounds=CGRect(x:v[6],y:v[7],width:v[8]-v[6],height:v[9]-v[7])
            var lineText=String(decoding:text.prefix{ $0 != 0 },as:UTF16.self)
            if Int(v[31])>1,let pdfPage=document.page(at:page),let read=pdfPage.selection(for:bounds.insetBy(dx:-0.5,dy:bounds.height*0.25))?.string?.trimmingCharacters(in:.whitespacesAndNewlines),!read.contains("\n") {
                // PDFKit's reading of the line has better word spacing; use it when it holds exactly the same letters.
                let squash:(String)->String={$0.filter{!$0.isWhitespace}}
                if !read.isEmpty && squash(read) == squash(lineText) {lineText=read}
            }
            var o=PDFOriginalObject(page:page,index:Int(v[1]),image:v[5] == 3,bounds:bounds,text:lineText,size:v[10])
            o.point=point
            o.depth=depth;o.path=(0...depth).map{Int(v[1+$0])}
            o.color=[Int(v[12]),Int(v[13]),Int(v[14])];o.alpha=Int(v[15]);o.invisible=v[17] == 1
            o.matrix=Array(v[18...23]);o.fontFlags=Int(v[24]);o.fontWeight=Int(v[25]);o.italicAngle=Int(v[26]);o.embedded=v[27] == 1;o.onlyTextForm=v[30] == 1
            o.pdfFontName=String(cString:font)
            let members=Int(v[31])
            if members>1 && members<=group.count {o.group=group.prefix(members).map{Int($0)}}
            return o
        }
    }
    /// Bounds of text, image and invisible OCR text objects (also inside form XObjects), keyed by page index.
    static func objectBoxes(_ document:PDFDocument)throws->[Int:[PDFObjectBox]] {
        try session(document){input,_ in
            var values=[Double](repeating:0,count:8*20000)
            let count=Int(nativeBoxes(input,&values,20000))
            guard count>=0 else{return [:]}
            var result:[Int:[PDFObjectBox]]=[:]
            for i in 0..<count {let v=Array(values[(i*8)..<(i*8+8)]);result[Int(v[0]),default:[]].append(PDFObjectBox(rect:CGRect(x:v[2],y:v[3],width:v[4]-v[2],height:v[5]-v[3]),type:Int(v[1]),pixels:CGSize(width:v[6],height:v[7])))}
            for (page,boxes) in result {result[page]=mergedLines(boxes)}
            return result
        }
    }
    /// Joins text boxes that sit on one line next to each other (letters or words stored separately) into one outline.
    static func mergedLines(_ boxes:[PDFObjectBox])->[PDFObjectBox] {
        var others=boxes.filter{$0.type != 1}
        var lines:[CGRect]=[]
        for r in boxes.filter({$0.type == 1}).map(\.rect).sorted(by:{$0.minX<$1.minX}) {
            // Same line: the boxes overlap vertically by at least half the smaller one (tall and short letters differ),
            // and the gap between them is under about one line height.
            if let i=lines.lastIndex(where:{line in
                let small=max(1,min(line.height,r.height)),big=max(line.height,r.height)
                let overlap=min(line.maxY,r.maxY)-max(line.minY,r.minY)
                return overlap>=small*0.5 && r.minX-line.maxX<big*0.9 && r.maxX>line.minX-big*0.2
            }) {lines[i]=lines[i].union(r)} else {lines.append(r)}
        }
        others+=lines.map{PDFObjectBox(rect:$0,type:1,pixels:.zero)}
        return others
    }
    /// PDF text extraction drops trailing spaces and merges repeated spaces, so compare without whitespace.
    static func verifies(_ document:PDFDocument,page:Int,text:String)->Bool {
        let squash:(String)->String={String($0.unicodeScalars.filter{!CharacterSet.whitespacesAndNewlines.contains($0)})}
        let wanted=squash(text)
        guard !wanted.isEmpty,let content=document.page(at:page)?.string else{return false}
        let flat=squash(content)
        if flat.contains(wanted) { return true }
        // Text extraction can reorder words on lines with leading spaces; accept when every typed word is present.
        let words=text.split(whereSeparator:{$0.isWhitespace}).map(String.init)
        return !words.isEmpty && words.allSatisfy{flat.contains($0)}
    }
    /// Characters the standard PDF fonts (WinAnsi encoding) can draw.
    static func supported(_ text:String)->Bool {
        let extra:Set<UInt32>=[0x2018,0x2019,0x201C,0x201D,0x2013,0x2014,0x2022,0x2026,0x20AC,0x2122]
        return text.unicodeScalars.allSatisfy{($0.value>=32 && $0.value<=126)||($0.value>=0xA0 && $0.value<=0xFF)||extra.contains($0.value)}
    }
    static func readResult(_ output:String,_ success:Int32)throws->PDFDocument {
        guard success == 1,let pdf=PDFDocument(url:URL(fileURLWithPath:output)),pdf.pageCount>0,let data=pdf.dataRepresentation(),let result=PDFDocument(data:data) else{throw CompressionEngine.failure("The PDF edit could not be saved. Your workspace is unchanged.")};return result
    }
    /// Adds a CoreGraphics patch as a form XObject; removes the object at `path` (if any) and invisible OCR text in `clear`.
    static func place(_ document:PDFDocument,page:Int,removing path:[Int],patch:Data,matrix m:CGAffineTransform,clear:CGRect,verify text:String)throws->PDFDocument {
        try session(document){input,output in
            let p=path+[0,0,0,0]
            let ok=patch.withUnsafeBytes{raw in nativePlace(input,output,Int32(page),Int32(path.count-1),Int32(p[0]),Int32(p[1]),Int32(p[2]),Int32(p[3]),raw.baseAddress!,Int32(patch.count),m.a,m.b,m.c,m.d,m.tx,m.ty,clear.minX,clear.minY,clear.maxX,clear.maxY)}
            guard ok != 3 else{throw CompressionEngine.failure("This PDF engine cannot place local fonts. Your workspace is unchanged.")}
            let result=try readResult(output,ok)
            guard verifies(result,page:page,text:text) else{throw CompressionEngine.failure("Text verification failed. No changes were applied.")}
            return result
        }
    }
    /// Places every page of a patch PDF with its own matrix (picture edits), in one save.
    static func placePages(_ document:PDFDocument,page:Int,patch:Data,matrices:[CGAffineTransform])throws->PDFDocument {
        try session(document){input,output in
            let values:[Double]=matrices.flatMap{[Double($0.a),Double($0.b),Double($0.c),Double($0.d),Double($0.tx),Double($0.ty)]}
            let ok=patch.withUnsafeBytes{raw in values.withUnsafeBufferPointer{m in nativePlacePages(input,output,Int32(page),raw.baseAddress!,Int32(patch.count),m.baseAddress!,Int32(matrices.count))}}
            guard ok != 3 else{throw CompressionEngine.failure("This PDF engine cannot edit pictures. Your workspace is unchanged.")}
            return try readResult(output,ok)
        }
    }
    /// Add Text: real, selectable PDF text in a local font, with its baseline starting at `origin`.
    static func addText(_ document:PDFDocument,page:Int,origin:CGPoint,style:InlineTextStyle,text:String)throws->PDFDocument {
        let made=try PDFInkText.textPatch(text:text,face:style.face,size:CGFloat(style.size),color:style.nsColor,tracking:CGFloat(style.tracking),underline:style.underline,strike:style.strike)
        return try place(document,page:page,removing:[],patch:made.data,matrix:CGAffineTransform(translationX:origin.x-made.origin.x,y:origin.y-made.origin.y),clear:.zero,verify:text)
    }
    /// Image text: repaint the old letters with their background and draw the new text into the same pixels.
    static func replaceImageText(_ document:PDFDocument,object:PDFOriginalObject,scan:PDFPageScan,analysis:InkAnalysis,match:InkFontMatch,style:InlineTextStyle,text:String,alignment:Int,offset:CGPoint = .zero)throws->PDFDocument {
        guard !text.trimmingCharacters(in:.whitespaces).isEmpty else{throw CompressionEngine.failure("Type replacement text, or press Escape to cancel.")}
        let patch=try PDFInkText.imagePatch(scan:scan,analysis:analysis,match:match,text:text,face:style.face,sizePt:CGFloat(style.size),color:style.nsColor,trackingPt:CGFloat(style.tracking),alignment:alignment,underline:style.underline,strike:style.strike,offset:offset)
        return try place(document,page:object.page,removing:object.removePath,patch:patch.data,matrix:patch.matrix,clear:patch.clear,verify:text)
    }
    /// Compatibility entry point: replaces a text object using the panel state.
    static func replaceText(_ document:PDFDocument,object:PDFOriginalObject,state:PDFEditState)throws->PDFDocument {
        try replaceText(document,object:object,style:state.inlineStyle,keepOriginal:state.keepOriginalFont,text:state.text).0
    }
    /// Original PDF text. With `keepOriginal`, the text object keeps the PDF's own font, spacing and position and only its
    /// characters change, so the result is identical in style. When that font lacks a typed character (subset fonts hold
    /// only the glyphs a document used) or another font was chosen, the object is replaced by real text in the local face.
    static func replaceText(_ document:PDFDocument,object:PDFOriginalObject,style:InlineTextStyle,keepOriginal:Bool,text:String,offset:CGPoint = .zero,textChanged:Bool = true)throws->(PDFDocument,String) {
        guard !object.image,!text.isEmpty else{throw CompressionEngine.failure("Type replacement text, or press Escape to cancel.")}
        if object.depth>0 && !object.onlyTextForm {
            let (opened,line)=try flatten(document,object:object)
            return try replaceText(opened,object:line,style:style,keepOriginal:keepOriginal,text:text,offset:offset,textChanged:textChanged)
        }
        let moved=abs(offset.x)>0.01 || abs(offset.y)>0.01
        // Only moved: shift the object itself, so nothing else about it changes.
        if !textChanged && moved && (object.depth == 0 || object.onlyTextForm) {
            return (try transform(document,object:object,x:offset.x,y:offset.y,scale:1,degrees:0),"Text moved. Check the layout, then Save As.")
        }
        let utf16=Array(text.utf16)+[0]
        let label=fontLabel(object.pdfFontName)
        let available=features
        var reason:String?
        let m=object.matrix
        let horizontal=abs(m[1])<1e-3 && abs(m[2])<1e-3
        let decorated=style.underline || style.strike
        if keepOriginal,object.depth == 0,available & 1 != 0,!object.pdfFontName.isEmpty,!decorated || horizontal {
            let factor=object.size>0 && abs(style.size-object.size)>0.01 ? style.size/object.size : 1
            let alpha=Int((style.alpha*255).rounded())
            let recolor=style.color != object.color || alpha != object.alpha
            let outcome:(Int32,PDFDocument?,CGRect)=try session(document){input,output in
                var box=[Double](repeating:0,count:4)
                let code:Int32
                if object.group.count>1 {
                    let indices=object.group.map{Int32($0)}
                    code=indices.withUnsafeBufferPointer{nativeSetTextGroup(input,output,Int32(object.page),$0.baseAddress!,Int32(indices.count),Int32(object.index),utf16,factor,recolor ? 1:0,Int32(style.color[0]),Int32(style.color[1]),Int32(style.color[2]),Int32(alpha),&box)}
                } else {
                    code=nativeSetText(input,output,Int32(object.page),0,Int32(object.index),0,0,0,utf16,factor,recolor ? 1:0,Int32(style.color[0]),Int32(style.color[1]),Int32(style.color[2]),Int32(alpha),&box)
                }
                guard code == 1 else{return (code,nil,.zero)}
                let result=try readResult(output,code)
                return (code,verifies(result,page:object.page,text:text) ? result:nil,CGRect(x:box[0],y:box[1],width:box[2]-box[0],height:box[3]-box[1]))
            }
            if var result=outcome.1 {
                if moved {
                    // After a line is rewritten, its leftmost run holds all the text; earlier members no longer precede it.
                    let single=PDFOriginalObject(page:object.page,index:object.index-object.group.filter{$0<object.index}.count,image:false,bounds:object.bounds,text:text,size:object.size)
                    result=try transform(result,object:single,x:offset.x,y:offset.y,scale:1,degrees:0)
                }
                if decorated && outcome.2.width>0 {
                    // Bars across the PDF font's own text width, at the baseline.
                    let font=style.face.ctFont(size:CGFloat(style.size))
                    let line=CTLineCreateWithAttributedString(NSAttributedString(string:text,attributes:[kCTFontAttributeName as NSAttributedString.Key:font]))
                    let bars=FontFace.decorations(font:font,line:line,origin:CGPoint(x:outcome.2.minX+offset.x,y:m[5]+offset.y),underline:style.underline,strike:style.strike).map{CGRect(x:$0.minX,y:$0.minY,width:outcome.2.width,height:$0.height)}
                    let made=try PDFInkText.barsPatch(bars,color:style.nsColor)
                    result=try place(result,page:object.page,removing:[],patch:made.data,matrix:CGAffineTransform(translationX:made.origin.x,y:made.origin.y),clear:.zero,verify:text)
                }
                return (result,"Text replaced in the PDF's own font (\(label)). Check the layout, then Save As.")
            }
            if outcome.0 == 2 {reason="The PDF's own font (\(label)) does not contain some of the typed characters"}
        }
        if available & 6 == 6 {
            let face=style.face
            let made=try PDFInkText.textPatch(text:text,face:face,size:CGFloat(style.size),color:style.nsColor,tracking:CGFloat(style.tracking),underline:style.underline,strike:style.strike)
            let k=hypot(m[0],m[1])
            let placement=k>1e-6 ? CGAffineTransform(a:m[0]/k,b:m[1]/k,c:m[2]/k,d:m[3]/k,tx:m[4]+offset.x,ty:m[5]+offset.y) : CGAffineTransform(translationX:object.bounds.minX+offset.x,y:object.bounds.minY+object.bounds.height*0.22+offset.y)
            let matrix=CGAffineTransform(translationX:-made.origin.x,y:-made.origin.y).concatenating(placement)
            let result:PDFDocument
            if object.group.count>1 {
                let indices=object.group.map{Int32($0)}
                result=try session(document){input,output in
                    let ok=made.data.withUnsafeBytes{raw in indices.withUnsafeBufferPointer{nativePlaceGroup(input,output,Int32(object.page),$0.baseAddress!,Int32(indices.count),raw.baseAddress!,Int32(made.data.count),matrix.a,matrix.b,matrix.c,matrix.d,matrix.tx,matrix.ty)}}
                    let edited=try readResult(output,ok)
                    guard verifies(edited,page:object.page,text:text) else{throw CompressionEngine.failure("Text verification failed. No changes were applied.")}
                    return edited
                }
            } else {
                let path=object.depth>0 && object.onlyTextForm ? [object.path.first ?? object.index] : (object.path.isEmpty ? [object.index] : object.path)
                result=try place(document,page:object.page,removing:path,patch:made.data,matrix:matrix,clear:.zero,verify:text)
            }
            let used="\(face.displayName) \(points(style.size))"
            return (result,reason.map{"\($0), so \(used) from this Mac was used."} ?? "Text replaced with \(used). Check the layout, then Save As.")
        }
        // Last resort for engines without patch support: a standard PDF font.
        guard supported(text) else{throw CompressionEngine.failure("This text uses characters the replacement fonts cannot draw. Use one line of Latin letters, numbers and common punctuation (for example ’ “ ” – € é).")}
        return try session(document){input,output in
            let ok=nativeText(input,output,Int32(object.page),Int32(object.index),utf16,style.standardFont,Float(style.size),Int32(style.color[0]),Int32(style.color[1]),Int32(style.color[2]))
            let result=try readResult(output,ok)
            guard verifies(result,page:object.page,text:text) else{throw CompressionEngine.failure("Text verification failed. No changes were applied.")}
            return (result,"Original text replaced. Check the layout, then Save As.")
        }
    }
    /// Text inside form XObjects is moved onto the page first (same look, same place), because PDFium cannot remove an
    /// object from a form without losing the form's other text. The page text must read the same afterwards; then the
    /// line is picked again at the same point, now as page objects.
    static func flatten(_ document:PDFDocument,object:PDFOriginalObject)throws->(PDFDocument,PDFOriginalObject) {
        guard object.depth>0,!object.onlyTextForm else{return (document,object)}
        let squash:(String?)->String={($0 ?? "").filter{!$0.isWhitespace}}
        let opened:PDFDocument=try session(document){input,output in
            let p=object.path+[0,0,0,0]
            var top:Int32 = -1
            let ok=nativeExplode(input,output,Int32(object.page),Int32(object.depth),Int32(p[0]),Int32(p[1]),Int32(p[2]),Int32(p[3]),&top)
            guard ok != 3 else{throw CompressionEngine.failure("This PDF keeps the text inside a group WizLab cannot open. Your workspace is unchanged.")}
            let result=try readResult(output,ok)
            guard squash(result.page(at:object.page)?.string) == squash(document.page(at:object.page)?.string) else{throw CompressionEngine.failure("This PDF's text could not be prepared for editing safely. Your workspace is unchanged.")}
            return result
        }
        guard let line=try pick(opened,page:object.page,point:object.point),line.depth == 0,!line.image else{throw CompressionEngine.failure("The text could not be found again after preparing it. Your workspace is unchanged.")}
        return (opened,line)
    }
    static func transform(_ document:PDFDocument,object:PDFOriginalObject,x:Double,y:Double,scale:Double,degrees:Double,remove:Bool=false)throws->PDFDocument {
        if object.depth>0 && !object.onlyTextForm && !object.image {
            let (opened,line)=try flatten(document,object:object)
            return try transform(opened,object:line,x:x,y:y,scale:scale,degrees:degrees,remove:remove)
        }
        if object.group.count>1 {
            let indices=object.group.map{Int32($0)}
            return try session(document){input,output in try readResult(output,indices.withUnsafeBufferPointer{nativeTransformGroup(input,output,Int32(object.page),$0.baseAddress!,Int32(indices.count),x,y,scale,degrees,remove ? 1:0)})}
        }
        return try session(document){input,output in try readResult(output,nativeTransform(input,output,Int32(object.page),Int32(object.index),x,y,scale,degrees,remove ? 1:0))}
    }
    static func insertImage(_ document:PDFDocument,page:Int,replacing:Int = -1,image:CGImage)throws->PDFDocument {
        let width=image.width,height=image.height
        guard width*height<=25_000_000,let cg=CGContext(data:nil,width:width,height:height,bitsPerComponent:8,bytesPerRow:width*4,space:CGColorSpaceCreateDeviceRGB(),bitmapInfo:CGImageAlphaInfo.premultipliedFirst.rawValue|CGBitmapInfo.byteOrder32Little.rawValue),let pixels=cg.data else{throw CompressionEngine.failure("Image is too large to insert.")}
        cg.draw(image,in:CGRect(x:0,y:0,width:width,height:height))
        return try session(document){input,output in try readResult(output,nativeImage(input,output,Int32(page),Int32(replacing),pixels,Int32(width),Int32(height)))}
    }
}
