import SwiftUI
import AppKit
import PDFKit
import UniformTypeIdentifiers

enum PDFAction: String, CaseIterable, Identifiable {
    case merge = "Merge PDF"
    case split = "Split PDF"
    case compress = "Compress PDF"
    case toImages = "PDF to Images"
    case fromImages = "Images to PDF"
    case rotate = "Rotate PDF"
    case watermark = "Watermark PDF"
    case pageNumbers = "Page Numbers"
    var id: String { rawValue }
    var icon: String {
        switch self {
        case .merge: "square.on.square"
        case .split: "square.split.2x1"
        case .compress: "doc.zipper"
        case .toImages: "photo.on.rectangle.angled"
        case .fromImages: "doc.richtext"
        case .rotate: "rotate.right"
        case .watermark: "textformat"
        case .pageNumbers: "textformat.123"
        }
    }
    var detail: String {
        switch self {
        case .merge: "Combine PDFs in the order you select."
        case .split: "Save each page as its own PDF."
        case .compress: "Reduce embedded image size in PDFs."
        case .toImages: "Export every page as PNG or JPEG."
        case .fromImages: "Combine images into one PDF."
        case .rotate: "Turn all pages 90°, 180° or 270°."
        case .watermark: "Stamp custom text onto every page."
        case .pageNumbers: "Add a number to each page."
        }
    }
    var acceptsImages: Bool { self == .fromImages }
    var combinesFiles: Bool { self == .merge || self == .fromImages }
}

struct PDFResult: Identifiable {
    let id = UUID()
    let input: URL
    let output: URL?
    let status: String
    let before: Int
    let after: Int
}

enum PDFToolsEngine {
    static func source(_ url: URL) throws -> PDFDocument {
        guard let doc = PDFDocument(url: url), doc.pageCount > 0 else { throw CompressionEngine.failure("Cannot open this PDF.") }
        guard !doc.isEncrypted else { throw CompressionEngine.failure("Unlock the PDF before processing.") }
        return doc
    }
    static func data(_ doc: PDFDocument) throws -> Data {
        guard let data = doc.dataRepresentation(), let check = PDFDocument(data: data), check.pageCount == doc.pageCount else { throw CompressionEngine.failure("Could not create a valid PDF.") }
        return data
    }
    static func fileSize(_ url: URL) -> Int { (try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0 }
    static func render(_ page: PDFPage, format: String) throws -> Data {
        let image = page.thumbnail(of: CGSize(width: 2000, height: 2600), for: .mediaBox)
        guard let tiff = image.tiffRepresentation, let bitmap = NSBitmapImageRep(data: tiff), let output = bitmap.representation(using: format == "JPEG" ? .jpeg : .png, properties: format == "JPEG" ? [.compressionFactor: 0.9] : [:]) else { throw CompressionEngine.failure("Could not render PDF page.") }
        return output
    }
    static func run(_ action: PDFAction, files: [URL], policy: OutputPolicy, rotation: Int, format: String, mark: String, screen: Bool) -> [PDFResult] {
        var results: [PDFResult] = []
        if action.combinesFiles {
            do {
                let output = PDFDocument()
                for url in files {
                    if action == .merge {
                        let doc = try source(url)
                        for index in 0..<doc.pageCount { if let page = doc.page(at: index) { output.insert(page, at: output.pageCount) } }
                    } else {
                        guard let image = NSImage(contentsOf: url), let page = PDFPage(image: image) else { throw CompressionEngine.failure("Cannot read \(url.lastPathComponent).") }
                        output.insert(page, at: output.pageCount)
                    }
                }
                let bytes = try data(output)
                let saved = try policy.save(bytes, stem: action == .merge ? "Merged PDF" : "Images to PDF", ext: "pdf")
                results.append(PDFResult(input: files[0], output: saved, status: "Saved \(output.pageCount) pages", before: files.reduce(0) { $0 + fileSize($1) }, after: bytes.count))
            } catch { results.append(PDFResult(input: files[0], output: nil, status: error.localizedDescription, before: 0, after: 0)) }
            return results
        }
        for url in files {
            let before = fileSize(url)
            do {
                if action == .compress {
                    let bytes = try CompressionEngine.pdf(url, screen: screen)
                    if bytes.count >= before { results.append(PDFResult(input: url, output: nil, status: "Already compact · original kept", before: before, after: before)); continue }
                    let saved = try policy.save(bytes, stem: url.deletingPathExtension().lastPathComponent, ext: "pdf")
                    results.append(PDFResult(input: url, output: saved, status: "Compressed", before: before, after: bytes.count))
                    continue
                }
                let doc = try source(url)
                if action == .split || action == .toImages {
                    for index in 0..<doc.pageCount {
                        guard let page = doc.page(at: index) else { continue }
                        let bytes: Data
                        let ext: String
                        if action == .split {
                            let single = PDFDocument(); single.insert(page, at: 0)
                            bytes = try data(single); ext = "pdf"
                        } else { bytes = try render(page, format: format); ext = format == "JPEG" ? "jpg" : "png" }
                        let stem = url.deletingPathExtension().lastPathComponent + "_page_\(index + 1)"
                        let saved = try policy.save(bytes, stem: stem, ext: ext)
                        results.append(PDFResult(input: url, output: saved, status: "Page \(index + 1)", before: before, after: bytes.count))
                    }
                } else {
                    for index in 0..<doc.pageCount {
                        guard let page = doc.page(at: index) else { continue }
                        switch action {
                        case .rotate: page.rotation = (page.rotation + rotation) % 360
                        case .watermark, .pageNumbers:
                            let bounds = page.bounds(for: .mediaBox)
                            let width = min(bounds.width - 30, action == .watermark ? 360.0 : 90.0)
                            let frame = CGRect(x: bounds.midX - width / 2, y: action == .watermark ? bounds.midY - 24 : bounds.minY + 20, width: width, height: 48)
                            let annotation = PDFAnnotation(bounds: frame, forType: .freeText, withProperties: nil)
                            annotation.contents = action == .watermark ? mark : String(index + 1)
                            annotation.font = NSFont.systemFont(ofSize: action == .watermark ? 25 : 12, weight: .medium)
                            annotation.fontColor = NSColor.labelColor.withAlphaComponent(action == .watermark ? 0.38 : 0.85)
                            annotation.color = .clear
                            annotation.alignment = .center
                            page.addAnnotation(annotation)
                        default: break
                        }
                    }
                    let bytes = try data(doc)
                    let saved = try policy.save(bytes, stem: url.deletingPathExtension().lastPathComponent, ext: "pdf")
                    results.append(PDFResult(input: url, output: saved, status: "Saved \(doc.pageCount) pages", before: before, after: bytes.count))
                }
            } catch { results.append(PDFResult(input: url, output: nil, status: error.localizedDescription, before: before, after: 0)) }
        }
        return results
    }
}

@MainActor final class PDFToolModel: ObservableObject {
    @Published var files: [URL] = []
    @Published var selectedFile: URL?
    @Published var results: [PDFResult] = []
    @Published var busy = false
    @Published var status = "Choose files to get started."
    @Published var rotation = 90
    @Published var format = "PNG"
    @Published var mark = "CONFIDENTIAL"
    let action: PDFAction
    init(_ action: PDFAction) { self.action = action }
    func add(_ urls: [URL]) {
        let accepted = urls.filter { url in
            guard url.isFileURL, let type = UTType(filenameExtension: url.pathExtension) else { return false }
            return action.acceptsImages ? type.conforms(to: .image) : type.conforms(to: .pdf)
        }
        for url in accepted where !files.contains(url) { files.append(url) }
        if selectedFile == nil { selectedFile = accepted.first }
        status = accepted.isEmpty ? "Add \(action.acceptsImages ? "images" : "PDFs") to continue." : "\(files.count) files ready."
    }
    func choose() {
        let panel = NSOpenPanel(); panel.allowsMultipleSelection = true
        panel.allowedContentTypes = action.acceptsImages ? [.image] : [.pdf]
        if panel.runModal() == .OK { add(panel.urls) }
    }
    func start(policy: OutputPolicy, screen: Bool, history: HistoryStore) {
        guard !busy, !files.isEmpty, action != .watermark || !mark.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return }
        let files = files, action = action, rotation = rotation, format = format, mark = mark
        busy = true; results = []; status = "Processing \(files.count) files…"
        Task.detached(priority: .userInitiated) {
            let output = PDFToolsEngine.run(action, files: files, policy: policy, rotation: rotation, format: format, mark: mark, screen: screen)
            await MainActor.run {
                self.results = output; self.busy = false
                let success = output.filter { $0.output != nil }.count
                let failed = output.filter { $0.output == nil && !$0.status.hasPrefix("Already compact") }.count
                self.status = "Done · \(success) saved, \(failed) failed."
                for item in output { history.add(tool: action.rawValue, input: item.input, output: item.output, result: item.status, before: item.before, after: item.after, inputs: files, settings: ["rotation": String(rotation), "format": format, "mark": mark, "screen": String(screen)]) }
            }
        }
    }
}

struct PDFToolView: View {
    let action: PDFAction
    @StateObject private var model: PDFToolModel
    @EnvironmentObject var preferences: AppPreferences
    @EnvironmentObject var history: HistoryStore
    @EnvironmentObject var state: UtilityState
    init(action: PDFAction, model: PDFToolModel? = nil) { self.action = action; _model = StateObject(wrappedValue: model ?? PDFToolModel(action)) }
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 22) {
                StudioHeading(title: action.rawValue, subtitle: action.detail, icon: action.icon)
                HStack { StatusBadge(text: model.busy ? "Processing" : model.results.isEmpty ? "Ready" : "Completed", busy: model.busy, done: !model.results.isEmpty); Spacer(); Label("Processed locally", systemImage: "lock.shield").font(.caption).foregroundStyle(.secondary) }
                VStack(alignment: .leading, spacing: 18) {
                    PDFDropZone(acceptsImages: action.acceptsImages, choose: model.choose, add: model.add)
                    if !model.files.isEmpty {
                        HStack { Text("\(model.files.count) files selected").font(.headline); Spacer(); Button("Clear") { model.files = []; model.selectedFile = nil; model.results = [] } }
                        ScrollView(.horizontal) {
                            HStack(spacing: 9) {
                                ForEach(model.files, id: \.self) { file in
                                    Button { model.selectedFile = file } label: {
                                        Label(file.lastPathComponent, systemImage: action.acceptsImages ? "photo" : "doc.text")
                                            .lineLimit(1).padding(.horizontal, 11).padding(.vertical, 8)
                                            .background(model.selectedFile == file ? preferences.accent.opacity(0.16) : Color.primary.opacity(0.05), in: Capsule())
                                    }.buttonStyle(.plain)
                                }
                            }
                        }.scrollIndicators(.hidden)
                    }
                    if action == .rotate { Picker("Rotation", selection: $model.rotation) { Text("90° clockwise").tag(90); Text("180°").tag(180); Text("270° clockwise").tag(270) } }
                    if action == .toImages { Picker("Image format", selection: $model.format) { Text("PNG").tag("PNG"); Text("JPEG").tag("JPEG") } }
                    if action == .watermark { TextField("Watermark text", text: $model.mark) }
                    if action == .compress { Picker("Quality", selection: $preferences.pdfScreen) { Text("Balanced · smaller").tag(true); Text("Higher quality").tag(false) } }
                    HStack { Label(preferences.outputFolder.path, systemImage: "folder").lineLimit(1).truncationMode(.middle); Spacer(); Button("Change…", action: preferences.chooseFolder) }.font(.caption)
                }.padding(24).studioCard().disabled(model.busy)
                if let selected = model.selectedFile {
                    if action.acceptsImages {
                        if let image = NSImage(contentsOf: selected) {
                            VStack(alignment: .leading, spacing: 12) {
                                Text(selected.lastPathComponent).font(.subheadline.weight(.semibold))
                                Image(nsImage: image).resizable().scaledToFit().frame(maxWidth: .infinity).frame(height: 440)
                            }.padding(18).studioCard()
                        }
                    } else { PDFReaderPanel(url: selected) }
                }
                if model.busy { ProgressView() }
                if !model.results.isEmpty {
                    VStack(alignment: .leading, spacing: 14) {
                        HStack { Text("Results").font(.headline); Spacer(); Button("Export Report") { CSVReport.export(name: "IlyTools PDF Report", rows: [["Tool", "Input", "Output", "Status", "Before bytes", "After bytes"]] + model.results.map { [action.rawValue, $0.input.path, $0.output?.path ?? "", $0.status, String($0.before), String($0.after)] } + [["TOTAL", "", "", "\(model.results.filter { $0.output != nil }.count) saved; \(model.results.filter { $0.output == nil }.count) not saved", String(model.results.reduce(0) { $0 + $1.before }), String(model.results.reduce(0) { $0 + $1.after })]]) } }
                        ForEach(model.results) { item in HStack { VStack(alignment: .leading) { Text(item.input.lastPathComponent); Text(item.status).font(.caption).foregroundStyle(item.output == nil ? .red : .secondary) }; Spacer(); if let output = item.output { Button("Show") { NSWorkspace.shared.activateFileViewerSelecting([output]) } } } }
                    }.padding(24).studioCard()
                }
            }.padding(36).frame(maxWidth: 980).frame(maxWidth: .infinity)
        }.background(StudioBackground())
            .safeAreaInset(edge: .bottom) {
HStack { Text(model.status).font(.subheadline).foregroundStyle(.secondary); Spacer(); Button(action == .toImages ? "Convert PDF" : action.rawValue) { model.start(policy: preferences.policy, screen: preferences.pdfScreen, history: history) }.buttonStyle(StudioPrimaryButton()).disabled(model.busy || model.files.isEmpty) }
                .padding(.horizontal, 30).padding(.vertical, 16).background(.bar)
            }
            .onAppear {
                guard !model.busy else { state.pendingPDFReplay = nil; state.pendingPDFInputs = []; return }
                if let replay = state.pendingPDFReplay, replay.tool == action.rawValue {
                    let urls = (replay.inputs ?? [replay.input]).map { URL(fileURLWithPath: $0) }.filter { FileManager.default.fileExists(atPath: $0.path) }
                    model.files = []; model.selectedFile = nil
                    model.add(urls)
                    if let value = replay.settings?["rotation"], let degrees = Int(value) { model.rotation = degrees }
                    if let value = replay.settings?["format"] { model.format = value }
                    if let value = replay.settings?["mark"] { model.mark = value }
                    let screen = replay.settings?["screen"] == "true"
                    state.pendingPDFReplay = nil
                    if !urls.isEmpty { model.start(policy: preferences.policy, screen: screen, history: history) }
                } else if !state.pendingPDFInputs.isEmpty && !action.acceptsImages {
                    model.files = []; model.selectedFile = nil
                    model.add(state.pendingPDFInputs)
                    state.pendingPDFInputs = []
                } else if let input = state.pendingInput { model.add([input]); state.pendingInput = nil }
            }
    }
}

// MARK: - Convert: PDF to documents and images, documents to PDF

enum PDFConvertTarget: String, CaseIterable, Identifiable, Sendable {
    case docx = "Word (.docx)", odt = "OpenDocument (.odt)", rtf = "Rich Text (.rtf)", txt = "Plain text (.txt)", html = "Web page (.html)", markdown = "Markdown (.md)"
    case png = "PNG images", jpeg = "JPEG images", heic = "HEIC images", tiff = "TIFF images"
    var id: String { rawValue }
    var ext: String { switch self { case .docx: return "docx"; case .odt: return "odt"; case .rtf: return "rtf"; case .txt: return "txt"; case .html: return "html"; case .markdown: return "md"; case .png: return "png"; case .jpeg: return "jpg"; case .heic: return "heic"; case .tiff: return "tiff" } }
    var isImage: Bool { [.png, .jpeg, .heic, .tiff].contains(self) }
    var icon: String { isImage ? "photo" : self == .docx || self == .odt ? "doc.richtext" : self == .html ? "globe" : "doc.plaintext" }
    var imageType: String { switch self { case .jpeg: return "public.jpeg"; case .heic: return "public.heic"; case .tiff: return "public.tiff"; default: return "public.png" } }
}

enum PDFConvertEngine {
    /// The text of the chosen pages with its fonts (PDFKit). Pages without a text layer (scans) are read with OCR.
    static func attributedText(_ document: PDFDocument, pages: [Int], ocr: Bool) throws -> NSAttributedString {
        let result = NSMutableAttributedString()
        for (n, i) in pages.enumerated() {
            guard let page = document.page(at: i) else { continue }
            var text = page.attributedString ?? NSAttributedString()
            if text.string.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && ocr {
                text = NSAttributedString(string: try PDFEditEngine.recognize(page), attributes: [.font: NSFont.systemFont(ofSize: 12)])
            }
            if n > 0 { result.append(NSAttributedString(string: "\n\n")) }
            result.append(text)
        }
        return result
    }
    /// Writes the chosen pages as a document (`url`) or as one image per page (`url` is a folder). Returns the files made.
    static func export(_ data: Data, pages: [Int], target: PDFConvertTarget, ocr: Bool, to url: URL) throws -> [URL] {
        guard let document = PDFDocument(data: data), !pages.isEmpty else { throw CompressionEngine.failure("Cannot read this PDF.") }
        if target.isImage {
            var made: [URL] = []
            let base = url.lastPathComponent
            let folder = url.deletingLastPathComponent()
            for i in pages {
                guard let page = document.page(at: i) else { continue }
                let box = page.bounds(for: .mediaBox), scale = min(4, max(1, 2400 / max(box.width, box.height)))
                let size = NSSize(width: box.width * scale, height: box.height * scale)
                guard let cg = page.thumbnail(of: size, for: .mediaBox).cgImage(forProposedRect: nil, context: nil, hints: nil) else { continue }
                let file = folder.appendingPathComponent("\(base)-page-\(i + 1)").appendingPathExtension(target.ext)
                guard let dest = CGImageDestinationCreateWithURL(file as CFURL, target.imageType as CFString, 1, nil) else { throw CompressionEngine.failure("This Mac cannot write \(target.rawValue).") }
                CGImageDestinationAddImage(dest, cg, [kCGImageDestinationLossyCompressionQuality: 0.9] as CFDictionary)
                guard CGImageDestinationFinalize(dest) else { throw CompressionEngine.failure("Could not write \(file.lastPathComponent).") }
                made.append(file)
            }
            return made
        }
        let text = try attributedText(document, pages: pages, ocr: ocr)
        guard !text.string.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { throw CompressionEngine.failure("No text was found on these pages.") }
        let range = NSRange(location: 0, length: text.length)
        let output: Data
        switch target {
        case .docx: output = try text.data(from: range, documentAttributes: [.documentType: NSAttributedString.DocumentType.officeOpenXML])
        case .odt: output = try text.data(from: range, documentAttributes: [.documentType: NSAttributedString.DocumentType.openDocument])
        case .rtf: output = try text.data(from: range, documentAttributes: [.documentType: NSAttributedString.DocumentType.rtf])
        case .html: output = try text.data(from: range, documentAttributes: [.documentType: NSAttributedString.DocumentType.html])
        case .markdown:
            var lines: [String] = []
            for (n, i) in pages.enumerated() {
                let page = try attributedText(document, pages: [i], ocr: ocr).string.trimmingCharacters(in: .whitespacesAndNewlines)
                if pages.count > 1 { lines.append((n > 0 ? "\n" : "") + "## Page \(i + 1)\n") }
                lines.append(page.replacingOccurrences(of: "\n", with: "  \n"))
            }
            output = Data(lines.joined(separator: "\n").utf8)
        default: output = Data(text.string.utf8)
        }
        try output.write(to: url, options: .atomic)
        return [url]
    }
    /// Lays out a Word, OpenDocument, RTF, text or web document on A4 pages and returns the PDF.
    static func pdf(fromDocument url: URL) throws -> Data {
        let text: NSAttributedString
        do { text = try NSAttributedString(url: url, options: [:], documentAttributes: nil) }
        catch { throw CompressionEngine.failure("Cannot read \(url.lastPathComponent) as a document.") }
        guard text.length > 0 else { throw CompressionEngine.failure("\(url.lastPathComponent) is empty.") }
        let data = NSMutableData()
        var page = CGRect(x: 0, y: 0, width: 595, height: 842)
        guard let consumer = CGDataConsumer(data: data), let pdf = CGContext(consumer: consumer, mediaBox: &page, nil) else { throw CompressionEngine.failure("Cannot create the PDF.") }
        let framesetter = CTFramesetterCreateWithAttributedString(text as CFAttributedString)
        var start = 0
        repeat {
            pdf.beginPDFPage(nil)
            let frame = CTFramesetterCreateFrame(framesetter, CFRange(location: start, length: 0), CGPath(rect: page.insetBy(dx: 56, dy: 56), transform: nil), nil)
            CTFrameDraw(frame, pdf)
            pdf.endPDFPage()
            let visible = CTFrameGetVisibleStringRange(frame)
            guard visible.length > 0 else { break }
            start += visible.length
        } while start < text.length
        pdf.closePDF()
        return data as Data
    }
}
