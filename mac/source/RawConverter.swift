import SwiftUI
import AppKit
import ImageIO
import UniformTypeIdentifiers

enum ConverterEngine {
    static var readableTypes: [UTType] { (CGImageSourceCopyTypeIdentifiers() as! [String]).compactMap { UTType($0) } + [.svg] }
    static let formats: [(String, String, String)] = [("PNG", "public.png", "png"), ("JPEG", "public.jpeg", "jpg"), ("HEIC", "public.heic", "heic"), ("TIFF", "public.tiff", "tiff"), ("BMP", "com.microsoft.bmp", "bmp"), ("GIF", "com.compuserve.gif", "gif"), ("JPEG 2000", "public.jpeg-2000", "jp2"), ("ICNS", "com.apple.icns", "icns")]
    static var outputNames: [String] {
        let types = CGImageDestinationCopyTypeIdentifiers() as! [String]
        var names = formats.filter { types.contains($0.1) }.map { $0.0 }
        if FileManager.default.isExecutableFile(atPath: "/opt/homebrew/bin/cwebp") { names.append("WebP") }
        return names
    }
    static func convert(_ url: URL, format: String, quality: Double, edge: Int) throws -> (Data, String) {
        var image = try decode(url, edge: edge)
        return try encode(image: &image, format: format, quality: quality)
    }
    static func decode(_ url: URL, edge: Int) throws -> CGImage {
        if url.pathExtension.lowercased() == "svg" {
            guard let vector = NSImage(contentsOf: url) else { throw CompressionEngine.failure("This SVG could not be rendered. Check that it is a valid SVG file.") }
            let size = vector.size
            guard size.width.isFinite, size.height.isFinite, size.width > 0, size.height > 0,
                  size.width * size.height <= 100_000_000 else { throw CompressionEngine.failure("Choose an SVG up to 100 megapixels.") }
            // Raster output needs enough pixels to stay sharp when an SVG icon is enlarged.
            // “Original size” keeps large artwork intact and gives small vectors a 4K render canvas.
            let targetEdge = edge > 0 ? edge : max(4096, Int(max(size.width, size.height).rounded()))
            let ratio = min(1, CGFloat(targetEdge) / max(size.width, size.height))
            let width = max(1, Int((size.width * ratio).rounded())), height = max(1, Int((size.height * ratio).rounded()))
            guard let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { throw CompressionEngine.failure("Not enough memory to render this SVG.") }
            NSGraphicsContext.saveGraphicsState()
            defer { NSGraphicsContext.restoreGraphicsState() }
            NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
            vector.draw(in: CGRect(x: 0, y: 0, width: width, height: height), from: .zero, operation: .copy, fraction: 1)
            guard let image = context.makeImage() else { throw CompressionEngine.failure("SVG rendering failed.") }
            return image
        }
        guard let source = CGImageSourceCreateWithURL(url as CFURL, nil) else { throw CompressionEngine.failure("This format cannot be decoded on this Mac, or the image is damaged.") }
        // Icon files (.icns, .ico) hold one picture per size: the largest is used. Other multi-image files are skipped.
        let count = CGImageSourceGetCount(source)
        let iconFile = ["com.apple.icns", "com.microsoft.ico"].contains(CGImageSourceGetType(source) as String? ?? "")
        guard count == 1 || (iconFile && count > 1) else { throw CompressionEngine.failure("Export individual frames or pages first. Animated or multi-page files are skipped to avoid losing content.") }
        func area(_ i: Int) -> Int {
            let p = CGImageSourceCopyPropertiesAtIndex(source, i, nil) as? [CFString: Any] ?? [:]
            return (p[kCGImagePropertyPixelWidth] as? Int ?? 0) * (p[kCGImagePropertyPixelHeight] as? Int ?? 0)
        }
        let index = count == 1 ? 0 : (0..<count).max { area($0) < area($1) } ?? 0
        let props = CGImageSourceCopyPropertiesAtIndex(source, index, nil) as? [CFString: Any] ?? [:]
        let width = props[kCGImagePropertyPixelWidth] as? Int ?? 0, height = props[kCGImagePropertyPixelHeight] as? Int ?? 0
        guard width > 0, height > 0, Double(width) * Double(height) <= 100_000_000 else { throw CompressionEngine.failure("Choose an image up to 100 megapixels.") }
        let size = edge == 0 ? max(width, height) : min(edge, max(width, height))
        guard let image = CGImageSourceCreateThumbnailAtIndex(source, index, [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true, kCGImageSourceThumbnailMaxPixelSize: size] as CFDictionary) else { throw CompressionEngine.failure("Image decoding failed. Camera RAW compatibility depends on macOS.") }
        return image
    }
    /// A full Mac icon: the picture centred on a transparent square, at every size from 16 to 1024 pixels.
    static func icns(from image: CGImage) throws -> Data {
        let side = max(image.width, image.height)
        // Like iconutil: 16–512 px, plus each one at double size for Retina screens (144 dpi), so 1024 px is included.
        let data = NSMutableData(), sizes: [(Int, Int)] = [(16, 72), (32, 144), (32, 72), (64, 144), (128, 72), (256, 144), (256, 72), (512, 144), (512, 72), (1024, 144)]
        guard let destination = CGImageDestinationCreateWithData(data, "com.apple.icns" as CFString, sizes.count, nil) else { throw CompressionEngine.failure("ICNS is unavailable on this Mac.") }
        for (size, dpi) in sizes {
            guard let context = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { throw CompressionEngine.failure("Not enough memory.") }
            context.interpolationQuality = .high
            let scale = CGFloat(size) / CGFloat(side), w = CGFloat(image.width) * scale, h = CGFloat(image.height) * scale
            context.draw(image, in: CGRect(x: (CGFloat(size) - w) / 2, y: (CGFloat(size) - h) / 2, width: w, height: h))
            guard let scaled = context.makeImage() else { throw CompressionEngine.failure("Could not prepare the icon.") }
            CGImageDestinationAddImage(destination, scaled, [kCGImagePropertyDPIWidth: dpi, kCGImagePropertyDPIHeight: dpi] as CFDictionary)
        }
        guard CGImageDestinationFinalize(destination) else { throw CompressionEngine.failure("Could not encode ICNS. Try PNG.") }
        return data as Data
    }
    static func encode(image: inout CGImage, format: String, quality: Double) throws -> (Data, String) {
        if format == "ICNS" { return (try icns(from: image), "icns") }
        if ["JPEG", "BMP", "HEIC"].contains(format) {
            guard let context = CGContext(data: nil, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { throw CompressionEngine.failure("Not enough memory.") }
            let rect = CGRect(x: 0, y: 0, width: image.width, height: image.height)
            context.setFillColor(CGColor(gray: 1, alpha: 1)); context.fill(rect); context.draw(image, in: rect)
            guard let result = context.makeImage() else { throw CompressionEngine.failure("Could not prepare image.") }; image = result
        }
        let info = formats.first { $0.0 == format } ?? formats[0]
        let data = NSMutableData()
        guard let destination = CGImageDestinationCreateWithData(data, info.1 as CFString, 1, nil) else { throw CompressionEngine.failure("Output format unavailable on this Mac.") }
        CGImageDestinationAddImage(destination, image, [kCGImageDestinationLossyCompressionQuality: quality] as CFDictionary)
        guard CGImageDestinationFinalize(destination) else { throw CompressionEngine.failure("Could not encode \(format). Try PNG or JPEG.") }
        if format == "WebP" {
            let temp = FileManager.default.temporaryDirectory.appendingPathComponent("AdzimConvert-" + UUID().uuidString)
            try FileManager.default.createDirectory(at: temp, withIntermediateDirectories: true)
            defer { try? FileManager.default.removeItem(at: temp) }
            let input = temp.appendingPathComponent("input.png"), output = temp.appendingPathComponent("output.webp")
            try (data as Data).write(to: input)
            let process = Process(); process.executableURL = URL(fileURLWithPath: "/opt/homebrew/bin/cwebp")
            process.arguments = ["-quiet", "-q", String(Int(quality * 100)), input.path, "-o", output.path]
            process.standardOutput = FileHandle.nullDevice; process.standardError = FileHandle.nullDevice
            try process.run(); process.waitUntilExit()
            guard process.terminationStatus == 0 else { throw CompressionEngine.failure("WebP encoding failed.") }
            return (try Data(contentsOf: output), "webp")
        }
        return (data as Data, info.2)
    }
    static func save(_ data: Data, source: URL, folder: URL, ext: String) throws -> URL {
        let stem = source.deletingPathExtension().lastPathComponent + "_converted"
        var n = 1
        while true {
            let url = folder.appendingPathComponent(stem + (n == 1 ? "" : "_\(n)")).appendingPathExtension(ext)
            do { try data.write(to: url, options: .withoutOverwriting); return url }
            catch let e as NSError where e.domain == NSCocoaErrorDomain && e.code == NSFileWriteFileExistsError { n += 1 }
        }
    }
}

@MainActor final class RawModel: ObservableObject {
    @Published var files: [URL] = []
    @Published var output = UserDefaults.standard.string(forKey: "rawOutput").map { URL(fileURLWithPath: $0) } ?? FileManager.default.urls(for: .picturesDirectory, in: .userDomainMask).first! { didSet { UserDefaults.standard.set(output.path, forKey: "rawOutput") } }
    @Published var format = UserDefaults.standard.string(forKey: "defaultImageFormat") ?? "PNG"
    @Published var quality = 0.9
    @Published var edge = 0
    @Published var status = "Choose images to get started."
    @Published var busy = false
    @Published var progress = 0.0
    @Published var completed: [URL] = []
    @Published var previewSource: URL?
    @Published var previewOutput: URL?
    @Published var report: [[String]] = []
    @Published var error: String?
    var task: Task<Void, Never>?
    var supportedSummary: String { ConverterEngine.readableTypes.compactMap(\.preferredFilenameExtension).map { $0.uppercased() }.sorted().joined(separator: " · ") }
    func add() {
        let panel = NSOpenPanel(); panel.allowedContentTypes = ConverterEngine.readableTypes; panel.allowsMultipleSelection = true
        if panel.runModal() == .OK { load(panel.urls) }
    }
    func load(_ urls: [URL]) {
        guard !busy else { return }
        for url in urls where url.isFileURL && !files.contains(url) { files.append(url) }
        completed = []; error = nil; status = "\(files.count) images ready."
    }
    func chooseOutput() {
        let panel = NSOpenPanel(); panel.canChooseFiles = false; panel.canChooseDirectories = true; panel.canCreateDirectories = true; panel.directoryURL = output
        if panel.runModal() == .OK, let url = panel.url { output = url }
    }
    func convert(policy: OutputPolicy, history: HistoryStore) {
        guard !busy, !files.isEmpty else { return }
        let jobs = files, format = format, quality = quality, edge = edge
        busy = true; completed = []; previewSource = nil; previewOutput = nil; report = []; error = nil; progress = 0
        task = Task.detached(priority: .userInitiated) { [self] in
            var successes: [URL] = [], failures: [String] = []
            for (index, url) in jobs.enumerated() {
                if Task.isCancelled { break }
                let before = (try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
                do {
                    let target = try autoreleasepool { () throws -> URL in
                        let (data, ext) = try ConverterEngine.convert(url, format: format, quality: quality, edge: edge)
                        return try policy.save(data, stem: url.deletingPathExtension().lastPathComponent, ext: ext)
                    }; successes.append(target)
                    let after = (try? target.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
                    await MainActor.run {
                        if self.previewSource == nil { self.previewSource = url; self.previewOutput = target }
                        self.report.append([url.path, target.path, "Saved", String(before), String(after)])
                        history.add(tool: "Image Converter", input: url, output: target, result: "Converted to \(format)", before: before, after: after, settings: ["format": format, "quality": String(quality), "edge": String(edge)])
                    }
                } catch {
                    let message = error.localizedDescription
                    failures.append("\(url.lastPathComponent): \(message)")
                    await MainActor.run { self.report.append([url.path, "", message, String(before), "0"]); history.add(tool: "Image Converter", input: url, output: nil, result: message, before: before) }
                }
                let snapshot = successes
                await MainActor.run { self.completed = snapshot; self.progress = Double(index + 1) / Double(jobs.count); self.status = "Processed \(index + 1) of \(jobs.count)…" }
            }
            let finished = successes.count, errors = failures, cancelled = Task.isCancelled
            await MainActor.run { self.busy = false; self.task = nil; self.status = "\(cancelled ? "Stopped" : "Done"). \(finished) \(format) files saved. \(errors.count) failed."; self.error = errors.isEmpty ? nil : errors.prefix(10).joined(separator: "\n") }
        }
    }
}

struct RawConverterView: View {
    @EnvironmentObject var raw: RawModel
    @EnvironmentObject var preferences: AppPreferences
    @EnvironmentObject var history: HistoryStore
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                StudioHeading(title: "Image Converter", subtitle: "One place for your images. Choose a format and make it yours.", icon: "arrow.triangle.2.circlepath")
                HStack { StatusBadge(text: raw.busy ? "Processing" : raw.completed.isEmpty ? "Ready" : "Completed", busy: raw.busy, done: !raw.completed.isEmpty); Spacer(); Label("Processed locally", systemImage: "lock.shield").font(.caption).foregroundStyle(.secondary) }
                VStack(alignment: .leading, spacing: 20) {
                    StudioDropArea(title: "Drop images here", detail: "SVG · RAW · PNG · JPEG · HEIC · WebP · more", symbol: "photo.stack", choose: raw.add, add: raw.load)
                    if !raw.files.isEmpty {
                        HStack { Text("\(raw.files.count) images selected").font(.headline); Spacer(); Button("Clear") { raw.files = []; raw.completed = []; raw.status = "Choose images to get started." } }
                        Text(raw.files.map(\.lastPathComponent).joined(separator: " · ")).font(.caption).foregroundStyle(.secondary).lineLimit(3)
                    }
                    Divider()
                    Picker("Convert to", selection: $raw.format) { ForEach(ConverterEngine.outputNames, id: \.self) { Text($0).tag($0) } }
                    HStack { Text("Quality"); Slider(value: $raw.quality, in: 0.1...1, step: 0.05); Text("\(Int(raw.quality * 100))%").monospacedDigit().frame(width: 45) }.disabled(!["JPEG", "HEIC", "JPEG 2000", "WebP"].contains(raw.format))
                    Picker("Longest edge", selection: $raw.edge) { Text("Original size").tag(0); Text("3840 px").tag(3840); Text("2560 px").tag(2560); Text("1920 px").tag(1920); Text("1280 px").tag(1280) }
                    Text("PNG, TIFF and WebP preserve transparency. JPEG, BMP and HEIC use a white background. Image metadata is removed.").font(.caption).foregroundStyle(.secondary)
                    Divider()
                    HStack { VStack(alignment: .leading, spacing: 4) { Text("Save to").font(.caption).foregroundStyle(.secondary); Text(preferences.outputFolder.path).lineLimit(1).truncationMode(.middle) }; Spacer(); Button("Change…", action: preferences.chooseFolder) }
                    DisclosureGroup("Supported input formats on this Mac") { Text(raw.supportedSummary).font(.caption).foregroundStyle(.secondary).padding(.top, 8) }
                    Text("Still images up to 100 MP. Animated or multi-page files are skipped to avoid losing frames. RAW camera compatibility depends on macOS.").font(.caption).foregroundStyle(.secondary)
                }.padding(26).studioCard().disabled(raw.busy)
                if raw.busy { ProgressView(value: raw.progress) }
                if let error = raw.error { Text(error).font(.caption).foregroundStyle(.red).textSelection(.enabled).padding(16).studioCard() }
                if let before = raw.previewSource, let after = raw.previewOutput, let data = try? Data(contentsOf: after) { VStack(alignment: .leading, spacing: 12) { Text("Before / After").font(.headline); CompressionBeforeAfter(input: before, output: data, pdf: false) }.padding(22).studioCard() }
                if !raw.completed.isEmpty { HStack { Button { NSWorkspace.shared.activateFileViewerSelecting(raw.completed) } label: { Label("Show converted files", systemImage: "folder") }; Button("Export Report") { CSVReport.export(name: "IlyTools Conversion Report", rows: [["Input", "Output", "Status", "Before bytes", "After bytes"]] + raw.report + [["TOTAL", "", "\(raw.report.filter { $0[2] == "Saved" }.count) saved; \(raw.report.filter { $0[2] != "Saved" }.count) failed", String(raw.report.reduce(0) { $0 + (Int($1[3]) ?? 0) }), String(raw.report.reduce(0) { $0 + (Int($1[4]) ?? 0) })]]) } } }
                Label("Processed on your Mac. Originals are never overwritten.", systemImage: "lock.shield").font(.caption).foregroundStyle(.secondary)
            }.padding(36).frame(maxWidth: 940).frame(maxWidth: .infinity)
        }.background(StudioBackground())
            .safeAreaInset(edge: .bottom) {
HStack { Text(raw.status).font(.subheadline).foregroundStyle(.secondary); Spacer(); if raw.busy { Button("Cancel") { raw.task?.cancel() } }; Button { raw.convert(policy: preferences.policy, history: history) } label: { Label("Convert Images", systemImage: "arrow.right").padding(8) }.buttonStyle(StudioPrimaryButton()).disabled(raw.busy || raw.files.isEmpty) }
                .padding(.horizontal, 30).padding(.vertical, 16).background(.bar)
            }
            .onChange(of: preferences.defaultImageFormat) { _, value in if !raw.busy && raw.files.isEmpty { raw.format = value } }
    }
}
