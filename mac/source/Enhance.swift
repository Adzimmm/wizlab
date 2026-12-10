import SwiftUI
import AppKit
import ImageIO
import UniformTypeIdentifiers

final class EnhanceJob: @unchecked Sendable {
    private let lock = NSLock()
    private var process: Process?
    private var stopped = false
    func cancel() { lock.lock(); stopped = true; let task = process; lock.unlock(); if task?.isRunning == true { task?.terminate() } }
    func launch(_ task: Process) throws {
        lock.lock(); defer { lock.unlock() }
        if stopped { throw CancellationError() }
        process = task; try task.run()
    }
    func check() throws { lock.lock(); defer { lock.unlock() }; if stopped { throw CancellationError() } }
}

struct EnhanceEngine {
    static func decode(_ url: URL) throws -> CGImage {
        guard let source = CGImageSourceCreateWithURL(url as CFURL, nil), let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any] else { throw SplitError.message("This image could not be opened.") }
        let w = properties[kCGImagePropertyPixelWidth] as? Int ?? 0, h = properties[kCGImagePropertyPixelHeight] as? Int ?? 0
        guard w > 0, h > 0, w * h <= 4_000_000 else { throw SplitError.message("Choose an image up to 4 megapixels for AI Enhance. Larger images use too much memory during local processing.") }
        let options: [CFString: Any] = [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true, kCGImageSourceThumbnailMaxPixelSize: max(w, h)]
        guard let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) else { throw SplitError.message("This image could not be decoded.") }
        return image
    }
    static func png(_ image: CGImage) throws -> Data {
        let data = NSMutableData()
        guard let dest = CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil) else { throw SplitError.message("Could not prepare PNG.") }
        CGImageDestinationAddImage(dest, image, nil)
        guard CGImageDestinationFinalize(dest) else { throw SplitError.message("Could not save PNG.") }
        return data as Data
    }
    static func run(image: CGImage, scale: Int, engine: URL, job: EnhanceJob, progress: @escaping @Sendable (Double) -> Void) throws -> CGImage {
        guard [1, 2, 4].contains(scale), image.width * image.height <= 4_000_000 else { throw SplitError.message("Unsupported image size or scale.") }
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("AdzimEnhance-" + UUID().uuidString)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let input = directory.appendingPathComponent("input.png"), output = directory.appendingPathComponent("output.png")
        try png(image).write(to: input)
        let task = Process(); task.executableURL = engine.appendingPathComponent("realesrgan-ncnn-vulkan")
        task.arguments = ["-i", input.path, "-o", output.path, "-m", engine.appendingPathComponent("models").path, "-n", "realesrgan-x4plus", "-s", "4", "-t", "128", "-j", "1:1:1", "-f", "png"]
        task.currentDirectoryURL = directory
        let pipe = Pipe(); task.standardOutput = pipe; task.standardError = pipe
        try job.launch(task)
        var pending = "", diagnostic = ""
        while true {
            let chunk = pipe.fileHandleForReading.availableData
            if chunk.isEmpty { break }
            let text = String(decoding: chunk, as: UTF8.self)
            diagnostic = String((diagnostic + text).suffix(3000)); pending += text
            while let range = pending.rangeOfCharacter(from: CharacterSet.newlines.union(CharacterSet(charactersIn: "\r"))) {
                let line = String(pending[..<range.lowerBound]).trimmingCharacters(in: .whitespaces)
                pending.removeSubrange(..<range.upperBound)
                if line.hasSuffix("%"), let value = Double(line.dropLast()) { progress(min(0.97, value / 100 * 0.97)) }
            }
        }
        task.waitUntilExit(); try job.check()
        guard task.terminationStatus == 0, let source = CGImageSourceCreateWithURL(output as CFURL, nil), let result = CGImageSourceCreateImageAtIndex(source, 0, [kCGImageSourceShouldCacheImmediately: true] as CFDictionary), result.width == image.width * 4, result.height == image.height * 4 else {
            throw SplitError.message("The local AI engine could not finish this image. Try a smaller image.\n" + String(diagnostic.suffix(500)))
        }
        try job.check()
        let w = image.width * scale, h = image.height * scale
        guard let context = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { throw SplitError.message("Not enough memory to prepare the enhanced image.") }
        context.interpolationQuality = .high
        context.draw(result, in: CGRect(x: 0, y: 0, width: w, height: h))
        // Replace engine alpha rather than multiplying it twice.
        if let bytes = context.data?.assumingMemoryBound(to: UInt8.self) {
            for y in 0..<h { for x in 0..<w {
                let offset = y * context.bytesPerRow + x * 4
                let alpha = Int(bytes[offset + 3])
                if alpha > 0 && alpha < 255 { for channel in 0..<3 { bytes[offset + channel] = UInt8(min(255, Int(bytes[offset + channel]) * 255 / alpha)) } }
                bytes[offset + 3] = 255
            } }
        }
        // Keep the original alpha mask, including partially transparent edges.
        context.setBlendMode(.destinationIn)
        context.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
        guard let final = context.makeImage() else { throw SplitError.message("Could not prepare the enhanced image.") }
        try job.check(); progress(1); return final
    }
}

@MainActor final class EnhanceModel: ObservableObject {
    @Published var comparison = 0.5
    @Published var previewMode = "Compare"
    @Published var source: CGImage?
    @Published var result: CGImage?
    @Published var filename = ""
    @Published var sourceURL: URL?
    @Published var batchFiles: [URL] = []
    @Published var batchResults: [CompressionResult] = []
    @Published var scale = 2 { didSet { if !busy { result = nil; saved = nil; status = source == nil ? "Choose an image to get started." : "Ready to enhance." } } }
    @Published var busy = false
    @Published var hovering = false
    @Published var progress = 0.0
    @Published var status = "Choose an image to get started."
    @Published var error: String?
    @Published var folderName = "Enhanced Images"
    @Published var destination = FileManager.default.urls(for: .picturesDirectory, in: .userDomainMask).first!
    @Published var saved: URL?
    private var job: EnhanceJob?
    private var batchTask: Task<Void, Never>?
    var engine: URL? { Bundle.main.resourceURL?.appendingPathComponent("AIEngine") }
    func open() {
        let panel = NSOpenPanel(); panel.allowedContentTypes = [.png, .jpeg, .heic, .tiff, .bmp, .webP]; panel.allowsMultipleSelection = true
        if panel.runModal() == .OK, let url = panel.urls.first { load(url); batchFiles = Array(panel.urls.prefix(50)); batchResults = []; status = batchFiles.count > 1 ? "\(batchFiles.count) images ready for batch enhancement." : "Ready to enhance." }
    }
    func load(_ url: URL) {
        guard !busy else { return }
        do { source = try EnhanceEngine.decode(url); sourceURL = url; batchFiles = [url]; batchResults = []; filename = url.deletingPathExtension().lastPathComponent; comparison = 0.5; previewMode = "Compare"; result = nil; saved = nil; progress = 0; status = "Ready to enhance." }
        catch { self.error = error.localizedDescription }
    }
    func chooseFolder() {
        let panel = NSOpenPanel(); panel.canChooseFiles = false; panel.canChooseDirectories = true; panel.canCreateDirectories = true; panel.directoryURL = destination
        if panel.runModal() == .OK, let url = panel.url { destination = url }
    }
    func start() {
        guard !busy, let source, let engine else { return }
        guard FileManager.default.isExecutableFile(atPath: engine.appendingPathComponent("realesrgan-ncnn-vulkan").path), FileManager.default.fileExists(atPath: engine.appendingPathComponent("models/realesrgan-x4plus.bin").path) else { error = "The AI engine is missing. Reinstall this app."; return }
        let job = EnhanceJob(); self.job = job; busy = true; progress = 0; result = nil; saved = nil; status = "Enhancing on your Mac…"; let scale = scale
        Task.detached(priority: .userInitiated) {
            do {
                let result = try EnhanceEngine.run(image: source, scale: scale, engine: engine, job: job) { value in Task { @MainActor in if self.busy && self.job === job { self.progress = value } } }
                await MainActor.run { self.result = result; self.busy = false; self.job = nil; self.progress = 1; self.status = "Enhanced. Compare the preview, then export." }
            } catch {
                await MainActor.run { self.busy = false; self.job = nil; if error is CancellationError { self.status = "Enhancement cancelled." } else { self.status = "Enhancement could not be completed."; self.error = error.localizedDescription } }
            }
        }
    }
    func startBatch(policy: OutputPolicy, history: HistoryStore) {
        guard !busy, batchFiles.count > 1, let engine else { return }
        guard FileManager.default.isExecutableFile(atPath: engine.appendingPathComponent("realesrgan-ncnn-vulkan").path), FileManager.default.fileExists(atPath: engine.appendingPathComponent("models/realesrgan-x4plus.bin").path) else { error = "The AI engine is missing. Reinstall this app."; return }
        let jobs = batchFiles, scale = scale
        busy = true; progress = 0; saved = nil; batchResults = []; status = "Enhancing 0 of \(jobs.count)…"
        batchTask = Task.detached(priority: .userInitiated) { [self] in
            for (index, url) in jobs.enumerated() {
                if Task.isCancelled { break }
                let before = (try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
                let currentJob = EnhanceJob()
                await MainActor.run { self.job = currentJob }
                do {
                    let (original, enhanced, output, after) = try autoreleasepool { () throws -> (CGImage, CGImage, URL, Int) in
                        let original = try EnhanceEngine.decode(url)
                        let enhanced = try EnhanceEngine.run(image: original, scale: scale, engine: engine, job: currentJob) { value in
                            Task { @MainActor in self.progress = (Double(index) + value) / Double(jobs.count) }
                        }
                        let data = try EnhanceEngine.png(enhanced)
                        let output = try policy.save(data, stem: url.deletingPathExtension().lastPathComponent + "_enhanced_\(scale)x", ext: "png")
                        return (original, enhanced, output, data.count)
                    }
                    await MainActor.run {
                        if self.batchResults.isEmpty { self.source = original; self.result = enhanced; self.sourceURL = url; self.filename = url.deletingPathExtension().lastPathComponent; self.saved = output }
                        self.batchResults.append(CompressionResult(name: url.lastPathComponent, before: before, after: after, output: output, message: "Enhanced \(scale)×"))
                        history.add(tool: "AI Enhance", input: url, output: output, result: "Enhanced \(scale)×", before: before, after: after, settings: ["scale": String(scale)])
                    }
                } catch {
                    let message = error.localizedDescription
                    await MainActor.run {
                        self.batchResults.append(CompressionResult(name: url.lastPathComponent, before: before, after: 0, output: nil, message: message))
                        history.add(tool: "AI Enhance", input: url, output: nil, result: message, before: before, settings: ["scale": String(scale)])
                    }
                }
                await MainActor.run { self.progress = Double(index + 1) / Double(jobs.count); self.status = "Enhanced \(index + 1) of \(jobs.count) images…" }
            }
            await MainActor.run { self.busy = false; self.job = nil; self.batchTask = nil; self.status = "Done · \(self.batchResults.filter { $0.output != nil }.count) saved, \(self.batchResults.filter { $0.output == nil }.count) failed." }
        }
    }
    func cancel() { status = "Cancelling…"; batchTask?.cancel(); job?.cancel() }
    func export() {
        guard let result, !busy else { return }
        let name = folderName.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty, name != ".", name != "..", !name.contains("/"), !name.contains(":"), !name.contains("\0") else { error = "Enter a folder name without / or : characters."; return }
        do {
            var folder = destination.appendingPathComponent(name, isDirectory: true); var suffix = 2
            while FileManager.default.fileExists(atPath: folder.path) { folder = destination.appendingPathComponent("\(name) \(suffix)", isDirectory: true); suffix += 1 }
            let data = try EnhanceEngine.png(result)
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: false)
            let url = folder.appendingPathComponent("\(filename)_enhanced_\(scale)x.png")
            do { try data.write(to: url, options: .atomic) } catch { try? FileManager.default.removeItem(at: folder); throw error }
            saved = url; status = "Saved to \(folder.lastPathComponent)."
        } catch { self.error = error.localizedDescription }
    }
}

struct EnhanceView: View {
    @EnvironmentObject var enhance: EnhanceModel
    @EnvironmentObject var splitter: Model
    @EnvironmentObject var state: UtilityState
    @EnvironmentObject var preferences: AppPreferences
    @EnvironmentObject var history: HistoryStore
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                HStack {
                    StudioHeading(title: "Image Enhancer", subtitle: "Local Real-ESRGAN AI · upscale 2× or 4× and compare details.", icon: "sparkles")
                    Spacer()
                    Label("On-device", systemImage: "lock.shield").font(.caption.weight(.medium)).foregroundStyle(.green).padding(10).background(Color.green.opacity(0.08), in: Capsule())
                }
                HStack(spacing: 16) {
                    Button(action: enhance.open) { Label(enhance.source == nil ? "Choose Images" : "Change Images", systemImage: "photo.badge.plus") }
                    if enhance.batchFiles.count > 1 { Text("\(enhance.batchFiles.count) selected · batch mode").font(.caption).foregroundStyle(.secondary) }
                    Spacer()
                    Text("Output size").font(.subheadline).foregroundStyle(.secondary)
                    Picker("Output size", selection: $enhance.scale) { Text("Original").tag(1); Text("2×").tag(2); Text("4×").tag(4) }.pickerStyle(.segmented).frame(width: 220).labelsHidden()
                }.disabled(enhance.busy)
                if let source = enhance.source {
                    VStack(spacing: 16) {
                        HStack {
                            Label(enhance.filename, systemImage: "photo").font(.subheadline).lineLimit(1)
                            Spacer()
                            if enhance.result != nil { Picker("Preview", selection: $enhance.previewMode) { Text("Compare").tag("Compare"); Text("Original").tag("Original"); Text("Enhanced").tag("Enhanced") }.pickerStyle(.segmented).frame(width: 270).labelsHidden() }
                        }
                        GeometryReader { geometry in
                            let ratio = CGFloat(source.width) / CGFloat(source.height)
                            let w = min(geometry.size.width, geometry.size.height * ratio)
                            let h = w / ratio
                            ZStack(alignment: .leading) {
                                Image(decorative: source, scale: 1).resizable().interpolation(.high).frame(width: w, height: h)
                                if let result = enhance.result, enhance.previewMode != "Original" {
                                    Image(decorative: result, scale: 1).resizable().interpolation(.high).frame(width: w, height: h).mask(alignment: .leading) { Rectangle().frame(width: enhance.previewMode == "Enhanced" ? w : w * enhance.comparison) }
                                    if enhance.previewMode == "Compare" { Rectangle().fill(.white).frame(width: 2, height: h).offset(x: w * enhance.comparison - 1).shadow(radius: 2) }
                                }
                            }.frame(width: w, height: h).clipped().frame(maxWidth: .infinity, maxHeight: .infinity)
                        }.frame(height: 360).background(Color.primary.opacity(0.035), in: RoundedRectangle(cornerRadius: 10))
                        if enhance.result != nil && enhance.previewMode == "Compare" {
                            HStack(spacing: 14) { Text("Enhanced").font(.caption.weight(.medium)); Slider(value: $enhance.comparison, in: 0...1); Text("Original").font(.caption).foregroundStyle(.secondary) }
                        }
                        HStack { Text("Original · \(source.width) × \(source.height)"); Spacer(); Text("Output · \(source.width * enhance.scale) × \(source.height * enhance.scale)") }.font(.caption).foregroundStyle(.secondary)
                    }.padding(20).background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 16)).overlay(RoundedRectangle(cornerRadius: 16).stroke(Color.primary.opacity(0.06)))
                } else {
                    Button(action: enhance.open) {
                        VStack(spacing: 14) { Image(systemName: "sparkles").font(.system(size: 40, weight: .light)).foregroundStyle(preferences.accent); Text("Drop an image here").font(.headline); Text("PNG, JPEG, HEIC, TIFF or WebP · up to 4 megapixels").font(.caption).foregroundStyle(.secondary); Text("Choose Image").fontWeight(.semibold).foregroundStyle(preferences.accent) }.frame(maxWidth: .infinity).frame(height: 320).background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 16)).overlay(RoundedRectangle(cornerRadius: 16).stroke(enhance.hovering ? preferences.accent : Color.primary.opacity(0.08), style: StrokeStyle(dash: [6, 4])))
                    }.buttonStyle(.plain)
                }
                HStack {
                    Label(enhance.status, systemImage: enhance.result == nil ? "sparkles" : "checkmark.circle.fill").font(.subheadline).foregroundStyle(enhance.result == nil ? Color.secondary : Color.green)
                    Spacer()
                    if enhance.busy { Button("Cancel", action: enhance.cancel) }
                    Button { if enhance.batchFiles.count > 1 { enhance.startBatch(policy: preferences.policy, history: history) } else { enhance.start() } } label: { Label(enhance.busy ? "Enhancing…" : enhance.batchFiles.count > 1 ? "Enhance \(enhance.batchFiles.count) Images" : "Enhance Image", systemImage: "sparkles").fontWeight(.semibold).padding(.horizontal, 16).padding(.vertical, 7) }.buttonStyle(.borderedProminent).disabled(enhance.source == nil || enhance.busy)
                }
                if enhance.busy { ProgressView(value: enhance.progress); Text("\(Int(enhance.progress * 100))% · Large images can take a few minutes.").font(.caption).foregroundStyle(.secondary) }
                if enhance.result != nil && enhance.batchFiles.count == 1 {
                    VStack(alignment: .leading, spacing: 16) {
                        Text("Export your enhanced image").font(.headline)
                        HStack { TextField("Folder name", text: $enhance.folderName).textFieldStyle(.roundedBorder); Text("PNG").font(.caption.weight(.medium)).foregroundStyle(.secondary) }
                        HStack { Label(enhance.destination.path, systemImage: "folder").font(.caption).lineLimit(1).truncationMode(.middle); Spacer(); Button("Change…") { preferences.chooseFolder(); enhance.destination = preferences.outputFolder } }
                        HStack {
                            Button { if let image = enhance.result { splitter.set(image, name: enhance.filename + "_enhanced"); state.selected = "splitter" } } label: { Label("Use in Image Splitter", systemImage: "rectangle.split.3x1") }
                            if let saved = enhance.saved { Button("Show in Finder") { NSWorkspace.shared.activateFileViewerSelecting([saved]) } }
                            Spacer(); Button("Export PNG", action: enhance.export).buttonStyle(.borderedProminent)
                        }
                    }.padding(22).background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 16))
                }
                if !enhance.batchResults.isEmpty {
                    VStack(alignment: .leading, spacing: 12) {
                        HStack { Text("Batch Results").font(.headline); Spacer(); Button("Export Report") { CSVReport.export(name: "IlyTools AI Enhance Report", rows: [["Input", "Output", "Status", "Before bytes", "After bytes"]] + enhance.batchResults.map { [$0.name, $0.output?.path ?? "", $0.message, String($0.before), String($0.after)] } + [["TOTAL", "", "\(enhance.batchResults.filter { $0.output != nil }.count) saved; \(enhance.batchResults.filter { $0.output == nil }.count) failed", String(enhance.batchResults.reduce(0) { $0 + $1.before }), String(enhance.batchResults.reduce(0) { $0 + $1.after })]]) } }
                        ForEach(enhance.batchResults) { item in HStack { Text(item.name).lineLimit(1); Spacer(); Text(item.message).font(.caption).foregroundStyle(item.output == nil ? .red : .secondary); if let output = item.output { Button("Show") { NSWorkspace.shared.activateFileViewerSelecting([output]) } } } }
                    }.padding(22).studioCard()
                }
                Text("Powered by Real-ESRGAN · Works offline · No API key needed").font(.caption).foregroundStyle(.tertiary)
            }.padding(36).frame(maxWidth: 980).frame(maxWidth: .infinity)
        }.background(StudioBackground())
        .onAppear { enhance.destination = preferences.outputFolder }
        .onChange(of: preferences.outputFolder) { _, folder in enhance.destination = folder }
        .onChange(of: enhance.saved) { _, output in if enhance.batchFiles.count == 1, let output, let input = enhance.sourceURL { history.add(tool: "AI Enhance", input: input, output: output, result: "Enhanced \(enhance.scale)×", settings: ["scale": String(enhance.scale)]) } }
        .onDrop(of: [UTType.fileURL.identifier], isTargeted: $enhance.hovering) { providers in
            guard !enhance.busy, let provider = providers.first else { return false }
            _ = provider.loadObject(ofClass: URL.self) { url, _ in if let url { Task { @MainActor in enhance.load(url) } } }; return true
        }
        .alert("AI Enhance", isPresented: Binding(get: { enhance.error != nil }, set: { if !$0 { enhance.error = nil } })) { Button("OK") { enhance.error = nil } } message: { Text(enhance.error ?? "") }
    }
}
