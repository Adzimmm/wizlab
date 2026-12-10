import SwiftUI
import AppKit
import ImageIO
import UniformTypeIdentifiers
import PDFKit
import Quartz

struct CompressionResult: Identifiable {
    let id = UUID()
    let name: String
    let before: Int
    let after: Int
    let output: URL?
    let message: String
}

enum CompressionEngine {
    static func failure(_ message: String) -> NSError { NSError(domain: "AdzimCompression", code: 1, userInfo: [NSLocalizedDescriptionKey: message]) }
    static func image(_ url: URL, format: String, quality: Double, maxEdge: Int) throws -> (Data, String) {
        guard let source = CGImageSourceCreateWithURL(url as CFURL, nil) else { throw failure("Cannot read this image.") }
        guard CGImageSourceGetCount(source) == 1 else { throw failure("Animated or multi-page images are not supported.") }
        let props = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any] ?? [:]
        let width = props[kCGImagePropertyPixelWidth] as? Int ?? 0
        let height = props[kCGImagePropertyPixelHeight] as? Int ?? 0
        let originalEdge = max(width, height)
        guard originalEdge > 0 else { throw failure("Image dimensions could not be read.") }
        let edge = maxEdge == 0 ? originalEdge : min(maxEdge, originalEdge)
        guard var image = CGImageSourceCreateThumbnailAtIndex(source, 0, [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true, kCGImageSourceThumbnailMaxPixelSize: edge] as CFDictionary) else { throw failure("Could not decode image.") }
        let alpha = ![CGImageAlphaInfo.none, .noneSkipFirst, .noneSkipLast].contains(image.alphaInfo)
        let selected = format == "Auto" ? (alpha ? "PNG" : "JPEG") : format
        if selected == "JPEG", alpha {
            guard let context = CGContext(data: nil, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { throw failure("Cannot prepare image.") }
            context.setFillColor(CGColor(gray: 1, alpha: 1)); context.fill(CGRect(x: 0, y: 0, width: image.width, height: image.height))
            context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
            guard let flattened = context.makeImage() else { throw failure("Cannot prepare JPEG.") }; image = flattened
        }
        let type = selected == "PNG" ? UTType.png : UTType.jpeg
        let data = NSMutableData()
        guard let target = CGImageDestinationCreateWithData(data, type.identifier as CFString, 1, nil) else { throw failure("Cannot prepare output.") }
        CGImageDestinationAddImage(target, image, [kCGImageDestinationLossyCompressionQuality: quality] as CFDictionary)
        guard CGImageDestinationFinalize(target) else { throw failure("Cannot encode image.") }
        return (data as Data, selected == "PNG" ? "png" : "jpg")
    }
    static func pdf(_ url: URL, screen: Bool) throws -> Data {
        try pdf(url, quality: screen ? 0.65 : 0.85, resolution: screen ? 144 : 300, maxSide: screen ? 2400 : 6000)
    }
    /// Re-encodes the images of a PDF as JPEG at `quality` (0...1), scaled to `resolution` dpi and at most `maxSide`
    /// pixels on their longest side. Text and vector graphics are kept as they are.
    static func pdf(_ url: URL, quality: Double, resolution: Double, maxSide: Int) throws -> Data {
        guard let document = PDFDocument(url: url), document.pageCount > 0 else { throw failure("Cannot read this PDF.") }
        guard !document.isEncrypted else { throw failure("Export an unlocked copy before compressing this PDF.") }
        let temporary = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".pdf")
        defer { try? FileManager.default.removeItem(at: temporary) }
        let properties: [String: Any] = ["Name": "Adzim PDF Compression", "FilterType": 1, "Domains": ["Applications": true], "FilterData": ["ColorSettings": ["ImageSettings": ["Compression Quality": max(0.05, min(1, quality)), "ImageCompression": "ImageJPEGCompress", "ImageScaleSettings": ["ImageResolution": max(36, resolution), "ImageScaleInterpolate": true, "ImageSizeMax": max(256, maxSide), "ImageSizeMin": 0]]]]]
        guard let filter = QuartzFilter(properties: properties) else { throw failure("PDF compression filter unavailable.") }
        guard document.write(to: temporary, withOptions: [PDFDocumentWriteOption(rawValue: "QuartzFilter"): filter]) else { throw failure("Could not write compressed PDF.") }
        let data = try Data(contentsOf: temporary)
        guard let check = PDFDocument(data: data), check.pageCount == document.pageCount else { throw failure("Could not create a valid compressed PDF.") }
        return data
    }
    static func save(_ data: Data, original: URL, folder: URL, ext: String) throws -> URL {
        let base = original.deletingPathExtension().lastPathComponent + "_compressed"
        var n = 1
        while true {
            let target = folder.appendingPathComponent(base + (n == 1 ? "" : "_\(n)")).appendingPathExtension(ext)
            do { try data.write(to: target, options: .withoutOverwriting); return target }
            catch let error as NSError where error.domain == NSCocoaErrorDomain && error.code == NSFileWriteFileExistsError { n += 1 }
        }
    }
}

@MainActor final class CompressorModel: ObservableObject {
    let pdf: Bool
    @Published var files: [URL] = []
    @Published var results: [CompressionResult] = []
    @Published var format = UserDefaults.standard.string(forKey: "defaultImageFormat") ?? "PNG"
    @Published var quality = UserDefaults.standard.object(forKey: "imageQuality") as? Double ?? 0.8
    @Published var maxEdge = 0
    @Published var screen = UserDefaults.standard.object(forKey: "pdfScreen") as? Bool ?? true
    @Published var busy = false
    @Published var progress = 0.0
    @Published var status = "Add files to get started."
    @Published var estimating = false
    @Published var estimatedBefore = 0
    @Published var estimatedAfter: Int?
    @Published var previewInput: URL?
    @Published var previewData: Data?
    var task: Task<Void, Never>?
    init(pdf: Bool) { self.pdf = pdf }
    var types: [UTType] { pdf ? [.pdf] : [.jpeg, .png, .heic, .tiff, .webP, .bmp] }
    func add(_ urls: [URL]) {
        guard !busy else { return }
        let accepted = urls.filter { url in guard let type = UTType(filenameExtension: url.pathExtension) else { return false }; return types.contains { type.conforms(to: $0) } }
        for url in accepted where !files.contains(url) { files.append(url) }
        results = []; estimatedAfter = nil; previewData = nil; status = "\(files.count) files ready." + (accepted.count < urls.count ? " Unsupported files skipped." : "")
    }
    func choose() {
        let panel = NSOpenPanel(); panel.allowedContentTypes = types; panel.allowsMultipleSelection = true
        if panel.runModal() == .OK { add(panel.urls) }
    }
    func estimate(quality: Double, screen: Bool) {
        guard !busy, !estimating, !files.isEmpty else { return }
        let jobs = files, format = format, edge = maxEdge, pdf = pdf
        estimating = true; estimatedAfter = nil; previewData = nil; status = "Estimating compressed size…"
        Task.detached(priority: .userInitiated) { [self] in
            var before = 0, after = 0
            var preview: Data?, first: URL?
            for url in jobs {
                let size = (try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
                before += size
                do {
                    let data = try pdf ? CompressionEngine.pdf(url, screen: screen) : CompressionEngine.image(url, format: format, quality: quality, maxEdge: edge).0
                    after += min(size, data.count)
                    if preview == nil { preview = data; first = url }
                } catch { after += size }
            }
            let snapshot = preview, input = first, beforeSnapshot = before, afterSnapshot = after
            await MainActor.run { self.estimatedBefore = beforeSnapshot; self.estimatedAfter = afterSnapshot; self.previewInput = input; self.previewData = snapshot; self.estimating = false; self.status = "Estimate ready for \(jobs.count) files." }
        }
    }
    func start(policy: OutputPolicy, quality: Double, screen: Bool, history: HistoryStore) {
        guard !busy, !files.isEmpty else { return }
        let jobs = files, format = format, edge = maxEdge, pdf = pdf
        busy = true; results = []; progress = 0; status = "Compressing…"
        task = Task.detached(priority: .userInitiated) { [self] in
            var all: [CompressionResult] = []
            for (index, url) in jobs.enumerated() {
                if Task.isCancelled { break }
                let result: CompressionResult = autoreleasepool {
                    var before = 0
                    do {
                        before = try url.resourceValues(forKeys: [.fileSizeKey]).fileSize ?? 0
                        let (data, ext) = try pdf ? (CompressionEngine.pdf(url, screen: screen), "pdf") : CompressionEngine.image(url, format: format, quality: quality, maxEdge: edge)
                        if data.count >= before { return CompressionResult(name: url.lastPathComponent, before: before, after: before, output: nil, message: "Already compact · original kept") }
                        let saved = try policy.save(data, stem: url.deletingPathExtension().lastPathComponent, ext: ext)
                        return CompressionResult(name: url.lastPathComponent, before: before, after: data.count, output: saved, message: "Saved \(Int((1 - Double(data.count) / Double(max(1, before))) * 100))%")
                    } catch { return CompressionResult(name: url.lastPathComponent, before: before, after: before, output: nil, message: "Error: \(error.localizedDescription)") }
                }
                all.append(result)
                let snapshot = all
                await MainActor.run {
                    self.results = snapshot; self.progress = Double(index + 1) / Double(jobs.count); self.status = "Processed \(index + 1) of \(jobs.count) files…"
                    history.add(tool: pdf ? "Compress PDF" : "Compress Images", input: url, output: result.output, result: result.message, before: result.before, after: result.after, settings: ["format": format, "quality": String(quality), "edge": String(edge), "screen": String(screen)])
                }
            }
            let cancelled = Task.isCancelled
            let saved = all.filter { $0.output != nil }.count
            let total = all.count
            let failed = all.filter { $0.message.hasPrefix("Error:") }.count
            await MainActor.run { self.busy = false; self.status = "\(cancelled ? "Stopped" : "Done"). \(saved) compressed, \(total - saved - failed) already compact, \(failed) failed."; self.task = nil }
        }
    }
    func cancel() { task?.cancel(); status = "Stopping after the current file…" }
}

struct FileCompressorView: View {
    let image: CompressorModel
    let pdf: CompressorModel
    @EnvironmentObject var state: UtilityState
    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Text("FILE COMPRESSOR").font(.system(size: 11, weight: .semibold)).tracking(1.5).foregroundStyle(.secondary)
                Spacer()
                Picker("File category", selection: $state.compressorCategory) { Text("Image").tag("Image"); Text("PDF").tag("PDF") }.pickerStyle(.segmented).frame(width: 220)
            }.padding(.horizontal, 36).padding(.top, 22).padding(.bottom, 8)
            if state.compressorCategory == "Image" { CompressorView(model: image) } else { CompressorView(model: pdf) }
        }.background(StudioBackground())
    }
}

struct CompressorView: View {
    @ObservedObject var model: CompressorModel
    @EnvironmentObject var preferences: AppPreferences
    @EnvironmentObject var history: HistoryStore
    func size(_ n: Int) -> String { ByteCountFormatter.string(fromByteCount: Int64(n), countStyle: .file) }
    var resultBefore: Int { model.results.reduce(0) { $0 + $1.before } }
    var resultAfter: Int { model.results.reduce(0) { $0 + $1.after } }
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                StudioHeading(title: "File Compressor", subtitle: model.pdf ? "PDF · Smaller files, with selectable text and vector content." : "Image · Lighter images for sharing, websites and everyday work.", icon: model.pdf ? "doc.zipper" : "photo.badge.arrow.down")
                HStack { StatusBadge(text: model.busy ? "Processing" : model.results.isEmpty ? "Ready" : "Completed", busy: model.busy, done: !model.results.isEmpty); Spacer(); Label("Processed locally", systemImage: "lock.shield").font(.caption).foregroundStyle(.secondary) }
                VStack(alignment: .leading, spacing: 20) {
                    Button(action: model.choose) {
                        VStack(spacing: 10) {
                            Image(systemName: model.pdf ? "doc.zipper" : "photo.badge.arrow.down").font(.system(size: 32)).foregroundStyle(preferences.accent)
                            Text(model.pdf ? "Drop PDFs here or choose files" : "Drop images here or choose files").font(.headline)
                            Text(model.pdf ? "Batch PDF compression · processed on your Mac" : "JPEG · PNG · HEIC · TIFF · WebP · BMP").font(.caption).foregroundStyle(.secondary)
                        }.frame(maxWidth: .infinity).padding(28).background(preferences.accent.opacity(0.07), in: RoundedRectangle(cornerRadius: 12))
                    }.buttonStyle(.plain)
                    .dropDestination(for: URL.self) { urls, _ in guard !model.busy else { return false }; model.add(urls); return true }
                    if !model.files.isEmpty {
                        HStack { Text("\(model.files.count) files selected").fontWeight(.medium); Spacer(); Button("Clear") { model.files = []; model.results = []; model.estimatedAfter = nil; model.previewData = nil; model.status = "Add files to get started." } }
                        Text(model.files.map(\.lastPathComponent).joined(separator: " · ")).font(.caption).foregroundStyle(.secondary).lineLimit(3)
                    }
                    Divider()
                    if model.pdf {
                        Picker("Compression", selection: $preferences.pdfScreen) { Text("Balanced · screen reading").tag(true); Text("Higher quality · 300 dpi").tag(false) }
                        Text("Compresses embedded images. Best results with photo or scanned PDFs. Review image detail before printing.").font(.caption).foregroundStyle(.secondary)
                    } else {
                        Picker("Output format", selection: $model.format) { ForEach(["Auto", "JPEG", "PNG"], id: \.self) { Text($0) } }
                        HStack { Text("JPEG quality"); Slider(value: $preferences.imageQuality, in: 0.1...1, step: 0.05); Text("\(Int(preferences.imageQuality * 100))%").monospacedDigit().frame(width: 42) }.disabled(model.format == "PNG")
                        Picker("Longest edge", selection: $model.maxEdge) { Text("Original size").tag(0); Text("2560 px").tag(2560); Text("1920 px").tag(1920); Text("1280 px").tag(1280); Text("800 px").tag(800) }
                        Text("Auto preserves transparency as PNG. JPEG uses a white background. PNG is lossless; choose a smaller edge to reduce it further. Image metadata is removed.").font(.caption).foregroundStyle(.secondary)
                    }
                    Divider()
                    HStack { VStack(alignment: .leading, spacing: 4) { Text("Save to").font(.caption).foregroundStyle(.secondary); Text(preferences.outputFolder.path).lineLimit(1).truncationMode(.middle) }; Spacer(); Button("Change…", action: preferences.chooseFolder) }
                }.padding(26).background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 18)).disabled(model.busy)
                if !model.files.isEmpty {
                    HStack { Button(model.estimating ? "Estimating…" : "Estimate Size & Preview") { model.estimate(quality: preferences.imageQuality, screen: preferences.pdfScreen) }.disabled(model.estimating || model.busy); Spacer() }
                }
                if let estimate = model.estimatedAfter {
                    VStack(alignment: .leading, spacing: 16) {
                        Text("Compression Preview").font(.headline)
                        HStack(spacing: 24) { metric("Original size", size(model.estimatedBefore)); metric("Estimated size", size(estimate)); metric("Estimated saving", "\(Int(100 * Double(max(0, model.estimatedBefore - estimate)) / Double(max(1, model.estimatedBefore))))%") }
                        if let input = model.previewInput, let data = model.previewData { CompressionBeforeAfter(input: input, output: data, pdf: model.pdf) }
                        Text("Estimate uses the selected settings. Actual output may differ slightly.").font(.caption).foregroundStyle(.secondary)
                    }.padding(24).studioCard()
                }
                if model.busy { ProgressView(value: model.progress) }
                if !model.results.isEmpty {
                    VStack(alignment: .leading, spacing: 14) {
                        HStack { Text("Results").font(.headline); Spacer(); Button("Export Report") { CSVReport.export(name: "IlyTools Compression Report", rows: [["File", "Before bytes", "After bytes", "Status", "Output"]] + model.results.map { [$0.name, String($0.before), String($0.after), $0.message, $0.output?.path ?? ""] } + [["TOTAL", String(resultBefore), String(resultAfter), "\(model.results.filter { $0.output != nil }.count) saved; \(model.results.filter { $0.message.hasPrefix("Error:") }.count) failed", ""]]) }; Button("Open Folder") { NSWorkspace.shared.open(preferences.outputFolder) } }
                        HStack(spacing: 24) { metric("Original", size(resultBefore)); metric("Final", size(resultAfter)); metric("Saved", "\(Int(100 * Double(max(0, resultBefore - resultAfter)) / Double(max(1, resultBefore))))%") }
                        Text("\(model.results.filter { $0.output != nil }.count) saved · \(model.results.filter { $0.message.hasPrefix("Error:") }.count) failed · \(model.results.filter { $0.output == nil && !$0.message.hasPrefix("Error:") }.count) already compact").font(.caption).foregroundStyle(.secondary)
                        if let result = model.results.first(where: { $0.output != nil }), let output = result.output, let input = model.files.first(where: { $0.lastPathComponent == result.name }), let data = try? Data(contentsOf: output) { CompressionBeforeAfter(input: input, output: data, pdf: model.pdf) }
                        Divider()
                        ForEach(model.results) { item in
                            HStack { VStack(alignment: .leading, spacing: 4) { Text(item.name).lineLimit(1); Text(item.message).font(.caption).foregroundStyle(item.message.hasPrefix("Error:") ? Color.red : Color.secondary) }; Spacer(); Text("\(size(item.before)) → \(size(item.after))").font(.caption).monospacedDigit(); if let output = item.output { Button("Show") { NSWorkspace.shared.activateFileViewerSelecting([output]) } } }
                        }
                    }.padding(24).background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 16))
                }
                Label("Originals stay untouched. Only smaller results are saved as new files.", systemImage: "lock.shield").font(.caption).foregroundStyle(.secondary)
            }.padding(40).frame(maxWidth: 980).frame(maxWidth: .infinity)
        }.background(StudioBackground())
            .safeAreaInset(edge: .bottom) {
                HStack {
                    Text(model.status).font(.subheadline).foregroundStyle(.secondary)
                    Spacer()
                    if model.busy { Button("Cancel", action: model.cancel) }
                    Button { model.start(policy: preferences.policy, quality: preferences.imageQuality, screen: preferences.pdfScreen, history: history) } label: { Label("Compress \(model.pdf ? "PDFs" : "Images")", systemImage: "arrow.down.right.and.arrow.up.left") }.buttonStyle(StudioPrimaryButton()).disabled(model.busy || model.files.isEmpty)
                }
                .padding(.horizontal, 30).padding(.vertical, 16).background(.bar)
            }
            .onChange(of: preferences.defaultImageFormat) { _, value in if !model.pdf && !model.busy && model.files.isEmpty { model.format = value } }
    }
    func metric(_ title: String, _ value: String) -> some View { VStack(alignment: .leading, spacing: 5) { Text(title).font(.caption).foregroundStyle(.secondary); Text(value).font(.title3.weight(.semibold)).monospacedDigit() }.frame(maxWidth: .infinity, alignment: .leading) }
}

struct CompressionBeforeAfter: View {
    let input: URL
    let output: Data
    let pdf: Bool
    var before: NSImage? { pdf ? PDFDocument(url: input)?.page(at: 0)?.thumbnail(of: CGSize(width: 480, height: 320), for: .mediaBox) : NSImage(contentsOf: input) }
    var after: NSImage? { pdf ? PDFDocument(data: output)?.page(at: 0)?.thumbnail(of: CGSize(width: 480, height: 320), for: .mediaBox) : NSImage(data: output) }
    var body: some View {
        HStack(spacing: 12) {
            preview(before, title: "Before")
            preview(after, title: "After")
        }
    }
    func preview(_ image: NSImage?, title: String) -> some View {
        VStack(alignment: .leading, spacing: 6) { Text(title).font(.caption.weight(.medium)); if let image { Image(nsImage: image).resizable().scaledToFit().frame(maxWidth: .infinity).frame(height: 180).background(Color.primary.opacity(0.035), in: RoundedRectangle(cornerRadius: 10)) } else { Text("Preview unavailable").frame(maxWidth: .infinity).frame(height: 180) } }.frame(maxWidth: .infinity)
    }
}
