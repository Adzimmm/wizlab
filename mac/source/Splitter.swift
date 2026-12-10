import SwiftUI
import AppKit
import UniformTypeIdentifiers
import ImageIO

enum SplitError: LocalizedError {
    case message(String)
    var errorDescription: String? { if case .message(let s) = self { return s }; return nil }
}

struct SlicePlan {
    let width: Int
    let height: Int
    let count: Int
    let tile: Int
    let padding: Bool
    var total: Int { count * tile }
    var offset: Int { padding ? 0 : max(0, (width - total) / 2) }
    init(width: Int, height: Int, count: Int, padding: Bool, targetWidth: Int? = nil) {
        self.width = width; self.height = height; self.count = max(1, min(count, width)); self.padding = padding
        tile = targetWidth ?? (padding ? Int(ceil(Double(width) / Double(self.count))) : width / self.count)
    }
    func render(_ source: CGImage, index: Int, jpeg: Bool) throws -> CGImage {
        guard let context = CGContext(data: nil, width: tile, height: height, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { throw SplitError.message("Unable to prepare image.") }
        if jpeg { context.setFillColor(CGColor.white); context.fill(CGRect(x: 0, y: 0, width: tile, height: height)) }
        context.draw(source, in: CGRect(x: -index * tile - offset, y: 0, width: width, height: height))
        guard let result = context.makeImage() else { throw SplitError.message("Unable to create slide.") }
        return result
    }
}

@MainActor final class Model: ObservableObject {
    @Published var zoom = 1.0
    @Published var dragging = false
    @Published var source: CGImage?
    @Published var image: NSImage?
    @Published var filename = ""
    @Published var sourceURL: URL?
    @Published var folderName = ""
    @Published var count = 5 { didSet { UserDefaults.standard.set(count, forKey: "slideCount") } }
    @Published var pixelWidth = 1080
    @Published var mode = "Slides"
    @Published var padding = true
    @Published var format = UserDefaults.standard.string(forKey: "exportFormat") ?? "PNG" { didSet { UserDefaults.standard.set(format, forKey: "exportFormat") } }
    @Published var destination: URL? = UserDefaults.standard.string(forKey: "exportLocation").map { URL(fileURLWithPath: $0) } { didSet { UserDefaults.standard.set(destination?.path, forKey: "exportLocation") } }
    @Published var exported: URL?
    @Published var error: String?
    @Published var busy = false
    @Published var progress = 0.0
    var plan: SlicePlan? {
        guard let source else { return nil }
        let target = min(source.width, max(1, pixelWidth))
        let n = mode == "Slides" ? max(1, min(100, count)) : (padding ? Int(ceil(Double(source.width) / Double(target))) : max(1, source.width / target))
        return SlicePlan(width: source.width, height: source.height, count: n, padding: padding, targetWidth: mode == "Width" ? target : nil)
    }
    func open() {
        let panel = NSOpenPanel(); panel.allowedContentTypes = [.png, .jpeg, .tiff, .heic, .bmp]; panel.allowsMultipleSelection = false
        if panel.runModal() == .OK, let url = panel.url { load(url) }
    }
    func load(_ url: URL) {
        guard let src = CGImageSourceCreateWithURL(url as CFURL, nil), let props = CGImageSourceCopyPropertiesAtIndex(src, 0, nil) as? [CFString: Any] else { error = "This image could not be opened."; return }
        let largest = max(props[kCGImagePropertyPixelWidth] as? Int ?? 1, props[kCGImagePropertyPixelHeight] as? Int ?? 1)
        let options: [CFString: Any] = [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true, kCGImageSourceThumbnailMaxPixelSize: largest]
        guard let cg = CGImageSourceCreateThumbnailAtIndex(src, 0, options as CFDictionary) else { error = "This image could not be decoded."; return }
        set(cg, name: url.deletingPathExtension().lastPathComponent)
        sourceURL = url
    }
    func set(_ cg: CGImage, name: String) {
        zoom = 1; source = cg; image = NSImage(cgImage: cg, size: NSSize(width: cg.width, height: cg.height)); filename = name; folderName = name; exported = nil; sourceURL = nil
        count = min(max(1, (UserDefaults.standard.object(forKey: "slideCount") as? Int) ?? 5), cg.width)
    }
    func paste() {
        guard let img = NSImage(pasteboard: .general), let cg = img.cgImage(forProposedRect: nil, context: nil, hints: nil) else { error = "Copy an image first, then paste it here."; return }
        set(cg, name: "Carousel")
    }
    func chooseLocation() {
        let p = NSOpenPanel(); p.canChooseDirectories = true; p.canChooseFiles = false; p.canCreateDirectories = true; p.prompt = "Choose Folder"
        if p.runModal() == .OK { destination = p.url }
    }
    func export() {
        guard let source, let plan else { return }
        if destination == nil { chooseLocation() }
        guard let destination else { return }
        let name = folderName.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty, name != ".", name != "..", !name.contains("/"), !name.contains(":"), !name.contains("\0") else { error = "Enter a folder name without / or : characters."; return }
        busy = true; progress = 0; exported = nil
        UserDefaults.standard.set(count, forKey: "slideCount")
        let jpeg = format == "JPEG"
        Task {
            var target: URL?
            do {
                var dir = destination.appendingPathComponent(name, isDirectory: true); var suffix = 2
                while FileManager.default.fileExists(atPath: dir.path) { dir = destination.appendingPathComponent("\(name) (\(suffix))", isDirectory: true); suffix += 1 }
                try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: false); target = dir
                for i in 0..<plan.count {
                    let result = try plan.render(source, index: i, jpeg: jpeg)
                    let url = dir.appendingPathComponent("\(i + 1).\(jpeg ? "jpg" : "png")")
                    guard let dest = CGImageDestinationCreateWithURL(url as CFURL, (jpeg ? UTType.jpeg.identifier : UTType.png.identifier) as CFString, 1, nil) else { throw SplitError.message("Could not create the output file.") }
                    CGImageDestinationAddImage(dest, result, [kCGImageDestinationLossyCompressionQuality: 0.95] as CFDictionary)
                    guard CGImageDestinationFinalize(dest) else { throw SplitError.message("Could not save the image. Check available disk space.") }
                    progress = Double(i + 1) / Double(plan.count)
                    try await Task.sleep(for: .milliseconds(5))
                }
                exported = dir
            } catch { if let target { try? FileManager.default.removeItem(at: target) }; self.error = error.localizedDescription }
            busy = false
        }
    }
}

struct ImagePreview: View {
    let image: NSImage
    let plan: SlicePlan
    let zoom: Double
    var body: some View {
                        GeometryReader { geo in
                            let fit = min((geo.size.width - 64) / Double(max(plan.width, plan.total)), (geo.size.height - 80) / Double(plan.height))
                            let scale = max(0.0001, fit) * zoom
                            ScrollView([.horizontal, .vertical]) {
                                ZStack(alignment: .topLeading) {
                                    Rectangle().fill(Color.gray.opacity(0.12))
                                    Image(nsImage: image).resizable().interpolation(.high).frame(width: Double(plan.width) * scale, height: Double(plan.height) * scale)
                                    ForEach(0..<plan.count, id: \.self) { i in
                                        let x = Double(plan.offset + i * plan.tile) * scale
                                        if i > 0 { Rectangle().fill(Color.accentColor).frame(width: 1.5, height: Double(plan.height) * scale).offset(x: x) }
                                        Text(String(i + 1)).font(.system(size: 10, weight: .semibold, design: .monospaced)).padding(.horizontal, 7).padding(.vertical, 4).background(.ultraThinMaterial, in: Capsule()).offset(x: x + 5, y: 7)
                                    }
                                    if !plan.padding && plan.width != plan.total {
                                        Color.black.opacity(0.5).frame(width: Double(plan.offset) * scale)
                                        Color.black.opacity(0.5).frame(width: Double(plan.width - plan.offset - plan.total) * scale).offset(x: Double(plan.offset + plan.total) * scale)
                                    }
                                }.frame(width: Double(max(plan.width, plan.total)) * scale, height: Double(plan.height) * scale).clipShape(RoundedRectangle(cornerRadius: 4))
                                    .padding(32).frame(minWidth: geo.size.width, minHeight: geo.size.height)
                            }
                        }
    }
}

struct ContentView: View {
    @EnvironmentObject var model: Model
    @EnvironmentObject var preferences: AppPreferences
    @EnvironmentObject var history: HistoryStore
    var body: some View {
        HStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 20) {
                HStack {
                    VStack(alignment: .leading, spacing: 4) {
                        Text("Image Splitter").font(.system(size: 24, weight: .semibold))
                        Text(model.image == nil ? "Turn a wide image into a seamless carousel." : model.filename).font(.subheadline).foregroundStyle(.secondary).lineLimit(1)
                    }
                    Spacer()
                    Button(action: model.open) { Label("Open Image", systemImage: "plus") }
                }
                ZStack {
                    RoundedRectangle(cornerRadius: 16).fill(Color(nsColor: .textBackgroundColor))
                    if let image = model.image, let plan = model.plan {
                        ImagePreview(image: image, plan: plan, zoom: model.zoom)
                    } else {
                        VStack(spacing: 16) {
                            Image(systemName: "rectangle.split.3x1").font(.system(size: 48, weight: .ultraLight)).foregroundStyle(Color.accentColor)
                            Text("Drop your carousel image here").font(.title3.weight(.medium))
                            Text("PNG, JPEG, HEIC or TIFF").foregroundStyle(.secondary)
                            Button("Choose Image", action: model.open).buttonStyle(.borderedProminent)
                            Text("or paste with ⇧⌘V").font(.caption).foregroundStyle(.tertiary)
                        }
                    }
                }.overlay(RoundedRectangle(cornerRadius: 16).stroke(model.dragging ? Color.accentColor : Color.primary.opacity(0.07), lineWidth: model.dragging ? 2 : 1))
                    .onDrop(of: [UTType.fileURL.identifier], isTargeted: $model.dragging) { providers in
                        guard let p = providers.first else { return false }
                        _ = p.loadObject(ofClass: URL.self) { url, _ in if let url { Task { @MainActor in model.load(url); model.zoom = 1 } } }; return true
                    }
                HStack {
                    if let p = model.plan { Text("\(p.width) × \(p.height) px").monospacedDigit(); Text("·"); Text("\(p.count) slides") }
                    Spacer()
                    Button("Fit") { model.zoom = 1 }
                    Slider(value: $model.zoom, in: 1...5).frame(width: 100).disabled(model.image == nil)
                    Text("\(Int(model.zoom * 100))%").monospacedDigit().frame(width: 42)
                }.font(.caption).foregroundStyle(.secondary)
            }.padding(28).frame(maxWidth: .infinity, maxHeight: .infinity)
            Divider()
            VStack(alignment: .leading, spacing: 22) {
                VStack(alignment: .leading, spacing: 14) {
                    heading("Slice settings")
                    Picker("Split by", selection: $model.mode) { Text("Slide count").tag("Slides"); Text("Target width").tag("Width") }
                    if model.mode == "Slides" {
                        Stepper(value: $model.count, in: 1...min(100, model.source?.width ?? 100)) { HStack { Text("Slides"); Spacer(); TextField("", value: $model.count, format: .number).frame(width: 48).multilineTextAlignment(.trailing) } }
                    } else { HStack { Text("Width (px)"); Spacer(); TextField("1080", value: $model.pixelWidth, format: .number).frame(width: 80) } }
                    Picker("Edges", selection: $model.padding) { Text("Pad to equal size").tag(true); Text("Crop to equal size").tag(false) }
                    if let p = model.plan {
                        VStack(alignment: .leading, spacing: 5) {
                            Text("\(p.tile) × \(p.height) px").font(.system(size: 21, weight: .medium, design: .rounded))
                            Text("per slide · \(p.count) files").font(.caption).foregroundStyle(.secondary)
                            if p.total != p.width { Text(p.padding ? "Adds \(p.total - p.width) px at the right edge." : "Crops \(p.width - p.total) px across outer edges.").font(.caption).foregroundStyle(.secondary) }
                        }.padding(14).frame(maxWidth: .infinity, alignment: .leading).background(Color.accentColor.opacity(0.07), in: RoundedRectangle(cornerRadius: 10))
                    }
                }.disabled(model.image == nil)
                Divider()
                VStack(alignment: .leading, spacing: 12) {
                    heading("Export")
                    Text("Folder name").font(.caption).foregroundStyle(.secondary)
                    TextField("My carousel", text: $model.folderName).textFieldStyle(.roundedBorder)
                    Button { preferences.chooseFolder(); model.destination = preferences.outputFolder } label: { HStack { Image(systemName: "folder"); Text(model.destination?.lastPathComponent ?? "Choose save location").lineLimit(1); Spacer(); Image(systemName: "chevron.right").font(.caption) } }.fastHelp(model.destination?.path ?? "Choose a parent folder")
                    Picker("Format", selection: $model.format) { Text("PNG").tag("PNG"); Text("JPEG").tag("JPEG") }
                    Text("Slides are saved in a new folder, numbered in order.").font(.caption).foregroundStyle(.secondary)
                }
                Spacer(minLength: 0)
                if model.busy { ProgressView(value: model.progress) }
                if let url = model.exported { Button { NSWorkspace.shared.open(url) } label: { Label("Open Folder", systemImage: "checkmark.circle.fill").foregroundStyle(.green).frame(maxWidth: .infinity) } }
                Button(action: model.export) { Text(model.busy ? "Exporting…" : "Export \(model.plan?.count ?? 0) Slides").fontWeight(.semibold).frame(maxWidth: .infinity).padding(.vertical, 7) }.buttonStyle(.borderedProminent).disabled(model.image == nil || model.busy || model.folderName.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }.padding(24).frame(width: 280).background(Color(nsColor: .controlBackgroundColor))
        }.frame(minWidth: 940, minHeight: 640).background(Color(nsColor: .windowBackgroundColor))
            .onAppear { model.destination = preferences.outputFolder }
            .onChange(of: preferences.outputFolder) { _, folder in model.destination = folder }
            .onChange(of: model.exported) { _, output in if let output, let input = model.sourceURL { history.add(tool: "Image Splitter", input: input, output: output, result: "Exported \(model.plan?.count ?? 0) slides") } }
            .disabled(model.busy)
            .alert("Something needs attention", isPresented: Binding(get: { model.error != nil }, set: { if !$0 { model.error = nil } })) { Button("OK") { model.error = nil } } message: { Text(model.error ?? "") }
    }
    func heading(_ title: String) -> some View { Text(title).font(.system(size: 15, weight: .semibold)) }
}

