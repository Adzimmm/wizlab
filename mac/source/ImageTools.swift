import SwiftUI
import AppKit
import ImageIO
import CoreImage
import UniformTypeIdentifiers

enum ImageAction: String, CaseIterable, Identifiable {
    case resize = "Resize Images"
    case crop = "Crop Images"
    case rotate = "Rotate Images"
    case flip = "Flip Images"
    var id: String { rawValue }
    var icon: String {
        switch self {
        case .resize: "arrow.up.left.and.arrow.down.right"
        case .crop: "crop.rotate"
        case .rotate: "rotate.right"
        case .flip: "arrow.left.and.right.righttriangle.left.righttriangle.right"
        }
    }
    var detail: String {
        switch self {
        case .resize: "Resize multiple images to a chosen longest edge."
        case .crop: "Crop images to a consistent aspect ratio."
        case .rotate: "Rotate images by 90°, 180° or 270°."
        case .flip: "Mirror images horizontally or vertically."
        }
    }
}

struct ImageToolResult: Identifiable {
    let id = UUID()
    let input: URL
    let output: URL?
    let status: String
    let before: Int
    let after: Int
}

enum ImageToolsEngine {
    static func decode(_ url: URL) throws -> CGImage {
        guard let source = CGImageSourceCreateWithURL(url as CFURL, nil), CGImageSourceGetCount(source) == 1 else { throw CompressionEngine.failure("Could not read this still image.") }
        let props = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any] ?? [:]
        let width = props[kCGImagePropertyPixelWidth] as? Int ?? 0
        let height = props[kCGImagePropertyPixelHeight] as? Int ?? 0
        guard width > 0, height > 0, Double(width) * Double(height) <= 100_000_000 else { throw CompressionEngine.failure("Choose an image up to 100 megapixels.") }
        guard let image = CGImageSourceCreateThumbnailAtIndex(source, 0, [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true, kCGImageSourceThumbnailMaxPixelSize: max(width, height)] as CFDictionary) else { throw CompressionEngine.failure("This image format cannot be decoded on this Mac.") }
        return image
    }
    static func transformed(_ image: CGImage, action: ImageAction, ratio: String, anchor: String, rotation: Int, flip: String) throws -> CGImage {
        if action == .crop {
            let parts = ratio.split(separator: ":").compactMap { Double($0) }
            guard parts.count == 2 else { throw CompressionEngine.failure("Invalid crop ratio.") }
            let target = parts[0] / parts[1]
            let current = Double(image.width) / Double(image.height)
            let width = current > target ? Int(Double(image.height) * target) : image.width
            let height = current > target ? image.height : Int(Double(image.width) / target)
            let x = (image.width - width) / 2
            let y = anchor == "Top" ? 0 : anchor == "Bottom" ? image.height - height : (image.height - height) / 2
            guard let output = image.cropping(to: CGRect(x: x, y: y, width: max(1, width), height: max(1, height))) else { throw CompressionEngine.failure("Could not crop image.") }
            return output
        }
        let orientation: CGImagePropertyOrientation = action == .rotate ? (rotation == 180 ? .down : rotation == 270 ? .left : .right) : (flip == "Vertical" ? .downMirrored : .upMirrored)
        let oriented = CIImage(cgImage: image).oriented(orientation)
        guard let output = CIContext(options: [.useSoftwareRenderer: false]).createCGImage(oriented, from: oriented.extent) else { throw CompressionEngine.failure("Could not transform image.") }
        return output
    }
    static func encode(_ image: CGImage, format: String, quality: Double) throws -> (Data, String) {
        var final = image
        if format == "JPEG" {
            guard let context = CGContext(data: nil, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { throw CompressionEngine.failure("Could not prepare JPEG.") }
            context.setFillColor(CGColor.white); context.fill(CGRect(x: 0, y: 0, width: image.width, height: image.height)); context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
            guard let flattened = context.makeImage() else { throw CompressionEngine.failure("Could not prepare JPEG.") }
            final = flattened
        }
        let data = NSMutableData()
        let type = format == "JPEG" ? UTType.jpeg : UTType.png
        guard let target = CGImageDestinationCreateWithData(data, type.identifier as CFString, 1, nil) else { throw CompressionEngine.failure("Could not prepare image output.") }
        CGImageDestinationAddImage(target, final, [kCGImageDestinationLossyCompressionQuality: quality] as CFDictionary)
        guard CGImageDestinationFinalize(target) else { throw CompressionEngine.failure("Could not save image.") }
        return (data as Data, format == "JPEG" ? "jpg" : "png")
    }
    static func run(_ action: ImageAction, url: URL, policy: OutputPolicy, format: String, quality: Double, edge: Int, ratio: String, anchor: String, rotation: Int, flip: String) throws -> URL {
        let data: Data
        let ext: String
        if action == .resize { (data, ext) = try ConverterEngine.convert(url, format: format, quality: quality, edge: edge) }
        else { (data, ext) = try encode(transformed(decode(url), action: action, ratio: ratio, anchor: anchor, rotation: rotation, flip: flip), format: format, quality: quality) }
        return try policy.save(data, stem: url.deletingPathExtension().lastPathComponent, ext: ext)
    }
}

@MainActor final class ImageToolModel: ObservableObject {
    let action: ImageAction
    @Published var files: [URL] = []
    @Published var results: [ImageToolResult] = []
    @Published var format = UserDefaults.standard.string(forKey: "defaultImageFormat") ?? "PNG"
    @Published var edge = 1920
    @Published var ratio = "1:1"
    @Published var anchor = "Center"
    @Published var rotation = 90
    @Published var flip = "Horizontal"
    @Published var busy = false
    @Published var progress = 0.0
    @Published var status = "Choose images to get started."
    var task: Task<Void, Never>?
    init(_ action: ImageAction) { self.action = action }
    func add(_ urls: [URL]) {
        let allowed = ConverterEngine.readableTypes
        for url in urls where url.isFileURL && !files.contains(url) {
            guard let type = UTType(filenameExtension: url.pathExtension), allowed.contains(where: { type.conforms(to: $0) }) else { continue }
            files.append(url)
        }
        status = "\(files.count) images ready."
    }
    func choose() {
        let panel = NSOpenPanel(); panel.allowsMultipleSelection = true; panel.allowedContentTypes = ConverterEngine.readableTypes
        if panel.runModal() == .OK { add(panel.urls) }
    }
    func start(policy: OutputPolicy, quality: Double, history: HistoryStore) {
        guard !busy, !files.isEmpty else { return }
        let jobs = files, action = action, format = format, edge = edge, ratio = ratio, anchor = anchor, rotation = rotation, flip = flip
        busy = true; progress = 0; results = []; status = "Processing…"
        task = Task.detached(priority: .userInitiated) { [self] in
            var items: [ImageToolResult] = []
            for (index, url) in jobs.enumerated() {
                if Task.isCancelled { break }
                let before = (try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
                let result: ImageToolResult
                do {
                    let output = try autoreleasepool { try ImageToolsEngine.run(action, url: url, policy: policy, format: format, quality: quality, edge: edge, ratio: ratio, anchor: anchor, rotation: rotation, flip: flip) }
                    let after = (try? output.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
                    result = ImageToolResult(input: url, output: output, status: "Saved", before: before, after: after)
                } catch { result = ImageToolResult(input: url, output: nil, status: error.localizedDescription, before: before, after: 0) }
                items.append(result)
                let snapshot = items
                await MainActor.run {
                    self.results = snapshot; self.progress = Double(index + 1) / Double(jobs.count); self.status = "Processed \(index + 1) of \(jobs.count)…"
                    history.add(tool: action.rawValue, input: url, output: result.output, result: result.status, before: result.before, after: result.after, settings: ["format": format, "edge": String(edge), "ratio": ratio, "anchor": anchor, "rotation": String(rotation), "flip": flip, "quality": String(quality)])
                }
            }
            let savedCount = items.filter { $0.output != nil }.count
            let failedCount = items.count - savedCount
            await MainActor.run { self.busy = false; self.task = nil; self.status = "Done · \(savedCount) saved, \(failedCount) failed." }
        }
    }
    func cancel() { task?.cancel(); status = "Stopping after current image…" }
}

struct ImageToolView: View {
    let action: ImageAction
    @StateObject private var model: ImageToolModel
    @EnvironmentObject var preferences: AppPreferences
    @EnvironmentObject var history: HistoryStore
    @EnvironmentObject var state: UtilityState
    init(action: ImageAction) { self.action = action; _model = StateObject(wrappedValue: ImageToolModel(action)) }
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 22) {
                StudioHeading(title: action.rawValue, subtitle: action.detail, icon: action.icon)
                HStack { StatusBadge(text: model.busy ? "Processing" : model.results.isEmpty ? "Ready" : "Completed", busy: model.busy, done: !model.results.isEmpty); Spacer(); Label("Processed locally", systemImage: "lock.shield").font(.caption).foregroundStyle(.secondary) }
                VStack(alignment: .leading, spacing: 18) {
                    Button(action: model.choose) { Label("Choose Images…", systemImage: "photo.badge.plus").frame(maxWidth: .infinity).padding(22) }.buttonStyle(.bordered)
                        .dropDestination(for: URL.self) { urls, _ in model.add(urls); return true }
                    if !model.files.isEmpty { HStack { Text("\(model.files.count) images selected").font(.headline); Spacer(); Button("Clear") { model.files = []; model.results = [] } }; Text(model.files.map(\.lastPathComponent).joined(separator: " · ")).font(.caption).foregroundStyle(.secondary).lineLimit(3) }
                    if action == .resize { Picker("Longest edge", selection: $model.edge) { Text("3840 px").tag(3840); Text("2560 px").tag(2560); Text("1920 px").tag(1920); Text("1280 px").tag(1280); Text("800 px").tag(800) } }
                    if action == .crop { Picker("Aspect ratio", selection: $model.ratio) { ForEach(["1:1", "4:5", "3:2", "16:9"], id: \.self) { Text($0) } }; Picker("Crop position", selection: $model.anchor) { Text("Top").tag("Top"); Text("Center").tag("Center"); Text("Bottom").tag("Bottom") } }
                    if action == .rotate { Picker("Rotation", selection: $model.rotation) { Text("90° clockwise").tag(90); Text("180°").tag(180); Text("270° clockwise").tag(270) } }
                    if action == .flip { Picker("Flip", selection: $model.flip) { Text("Horizontal").tag("Horizontal"); Text("Vertical").tag("Vertical") } }
                    Picker("Output format", selection: $model.format) { Text("PNG").tag("PNG"); Text("JPEG").tag("JPEG") }
                    HStack { Label(preferences.outputFolder.path, systemImage: "folder").lineLimit(1).truncationMode(.middle); Spacer(); Button("Change…", action: preferences.chooseFolder) }.font(.caption)
                }.padding(24).studioCard().disabled(model.busy)
                HStack { Text(model.status).font(.subheadline).foregroundStyle(.secondary); Spacer(); if model.busy { Button("Cancel", action: model.cancel) }; Button("Process Images") { model.start(policy: preferences.policy, quality: preferences.imageQuality, history: history) }.buttonStyle(.borderedProminent).disabled(model.busy || model.files.isEmpty) }
                if model.busy { ProgressView(value: model.progress) }
                if !model.results.isEmpty {
                    VStack(alignment: .leading, spacing: 14) {
                        HStack { Text("Results").font(.headline); Spacer(); Button("Export Report") { CSVReport.export(name: "IlyTools Image Report", rows: [["Tool", "Input", "Output", "Status", "Before bytes", "After bytes"]] + model.results.map { [action.rawValue, $0.input.path, $0.output?.path ?? "", $0.status, String($0.before), String($0.after)] } + [["TOTAL", "", "", "\(model.results.filter { $0.output != nil }.count) saved; \(model.results.filter { $0.output == nil }.count) failed", String(model.results.reduce(0) { $0 + $1.before }), String(model.results.reduce(0) { $0 + $1.after })]]) } }
                        if let first = model.results.first(where: { $0.output != nil }), let output = first.output, let data = try? Data(contentsOf: output) { CompressionBeforeAfter(input: first.input, output: data, pdf: false) }
                        ForEach(model.results) { item in HStack { Text(item.input.lastPathComponent); Spacer(); Text(item.status).font(.caption).foregroundStyle(item.output == nil ? .red : .secondary); if let output = item.output { Button("Show") { NSWorkspace.shared.activateFileViewerSelecting([output]) } } } }
                    }.padding(24).studioCard()
                }
            }.padding(36).frame(maxWidth: 980).frame(maxWidth: .infinity)
        }.background(StudioBackground())
            .onAppear {
                if let replay = state.pendingImageReplay, replay.tool == action.rawValue {
                    let input = URL(fileURLWithPath: replay.input)
                    model.add([input])
                    if let settings = replay.settings {
                        model.format = settings["format"] ?? model.format
                        model.edge = Int(settings["edge"] ?? "") ?? model.edge
                        model.ratio = settings["ratio"] ?? model.ratio
                        model.anchor = settings["anchor"] ?? model.anchor
                        model.rotation = Int(settings["rotation"] ?? "") ?? model.rotation
                        model.flip = settings["flip"] ?? model.flip
                    }
                    state.pendingImageReplay = nil
                    if !model.files.isEmpty { model.start(policy: preferences.policy, quality: Double(replay.settings?["quality"] ?? "") ?? preferences.imageQuality, history: history) }
                }
            }
    }
}
