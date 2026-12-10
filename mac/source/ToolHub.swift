import SwiftUI
import AppKit
import UniformTypeIdentifiers

enum HubCategory { case home, pdf, image }

struct ToolTile: Identifiable {
    let id: String
    let title: String
    let detail: String
    let icon: String
    let category: HubCategory
}

enum ToolCatalog {
    static let pdf: [ToolTile] = [pdfTile(.merge), pdfTile(.split), pdfTile(.compress), pdfTile(.toImages)]
    static func pdfTile(_ action: PDFAction) -> ToolTile {
        if action == .toImages { return ToolTile(id: "pdf:" + action.rawValue, title: "Convert PDF", detail: "Convert PDF pages to PNG or JPEG.", icon: "arrow.triangle.2.circlepath", category: .pdf) }
        return ToolTile(id: "pdf:" + action.rawValue, title: action.rawValue, detail: action.detail, icon: action.icon, category: .pdf)
    }
    static let image: [ToolTile] = [
        ToolTile(id: "splitter", title: "Image Splitter", detail: "Split a wide image into slides or equal-width slices.", icon: "square.grid.3x3", category: .image),
        ToolTile(id: "gif", title: "Video to GIF", detail: "Trim a video into a looping GIF. Preview before saving.", icon: "film.stack", category: .image),
        ToolTile(id: "raw", title: "Image Converter", detail: "Convert SVG, RAW and photos to popular formats.", icon: "arrow.triangle.2.circlepath", category: .image),
        ToolTile(id: "image-compressor", title: "Compress Images", detail: "Reduce image size in batches with a preview.", icon: "photo.badge.arrow.down", category: .image),
        ToolTile(id: "enhance", title: "Image Enhancer", detail: "AI upscale 2× or 4× with a before / after preview.", icon: "sparkles", category: .image),
    ]
    static let all = pdf + image
}

struct ToolHubView: View {
    let category: HubCategory
    @State private var search = ""
    @State private var favoritesOnly = false
    @State private var sortByName = false
    @State private var previewExpanded = true
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @EnvironmentObject var state: UtilityState
    @EnvironmentObject var preferences: AppPreferences
    @EnvironmentObject var history: HistoryStore
    @EnvironmentObject var converter: RawModel
    @EnvironmentObject var compressors: CompressorStore
    @EnvironmentObject var enhancer: EnhanceModel
    @EnvironmentObject var gif: VideoGIFModel
    @EnvironmentObject var splitter: Model
    private var filtered: [ToolTile] {
        let tools = category == .pdf ? ToolCatalog.pdf : category == .image ? ToolCatalog.image : ToolCatalog.all
        let results = tools.filter { tool in
            (!favoritesOnly || preferences.favoriteTools.contains(tool.id)) && (search.isEmpty || (tool.title + " " + tool.detail).localizedCaseInsensitiveContains(search))
        }
        return sortByName ? results.sorted { $0.title.localizedStandardCompare($1.title) == .orderedAscending } : results
    }
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                StudioHeading(title: category == .home ? "Less busywork. More creating." : category == .pdf ? "PDF Tools" : "Image Tools",
                              subtitle: category == .home ? "Small tools for the files you work with every day." : category == .pdf ? "Bring your documents together, make them lighter, or change their format." : "Convert, compress, enhance — or turn your favourite moment into a GIF.",
                              icon: category == .pdf ? "doc.richtext" : category == .image ? "photo.stack" : "square.grid.2x2")
                if category == .home && search.isEmpty && !favoritesOnly { featuredGIF }
                if category != .home {
                    WorkflowSteps(current: (category == .pdf ? state.pdfInbox : state.imageInbox).isEmpty ? 0 : 1)
                    if category == .pdf {
                        StudioDropArea(title: "Drop PDFs here", detail: "Add one or more PDFs. Your selection stays ready for the tool you choose.", symbol: "doc.badge.plus", choose: choosePDFs, add: state.addPDFs)
                    } else if let selected = state.selectedImage ?? state.imageInbox.first, !state.imageInbox.isEmpty {
                        imagePreview(selected)
                    } else {
                        StudioDropArea(title: "Drop images or a video here", detail: "Images for your tools · A video opens Video to GIF", symbol: "photo.badge.plus", choose: chooseImages, add: addImages)
                    }
                }
                if category != .image {
                HStack(spacing: 12) {
                    Image(systemName: "magnifyingglass").foregroundStyle(.secondary)
                    TextField("Find a tool…", text: $search).textFieldStyle(.plain).font(.system(size: 13))
                    if !search.isEmpty { Button { search = "" } label: { Image(systemName: "xmark.circle.fill") }.buttonStyle(.plain).fastHelp("Clear tool search").accessibilityLabel("Clear tool search") }
                    Spacer(minLength: 0)
                    Toggle(isOn: $favoritesOnly) { Label("Favorites", systemImage: favoritesOnly ? "star.fill" : "star") }.toggleStyle(.button).controlSize(.small)
                    Menu { Toggle("Sort A–Z", isOn: $sortByName) } label: { Image(systemName: "arrow.up.arrow.down") }.menuStyle(.borderlessButton).frame(width: 24).fastHelp("Sort tools").accessibilityLabel("Sort tools")
                }.padding(14).studioCard()
                }
                HStack {
                    Text(favoritesOnly ? "Your favorites" : search.isEmpty ? "Choose your next step" : "Search results").font(.system(size: 15, weight: .semibold))
                    Spacer()
                    Text("\(filtered.count) tools").font(.caption).foregroundStyle(.secondary)
                }
                if filtered.isEmpty {
                    ContentUnavailableView(favoritesOnly ? "No favorites yet" : "No tools found", systemImage: favoritesOnly ? "star" : "magnifyingglass", description: Text(favoritesOnly ? "Right-click a tool to add it to favorites." : "Try compress, convert, merge or GIF."))
                }
                LazyVGrid(columns: [GridItem(.adaptive(minimum: category == .image ? 180 : 310), spacing: 16)], spacing: 16) {
                    ForEach(filtered) { tool in
                        if category == .image { compactToolCard(tool) } else { toolCard(tool) }
                    }
                }.animation(reduceMotion ? nil : .easeInOut(duration: 0.18), value: favoritesOnly)
                if category == .pdf && !state.pdfInbox.isEmpty {
                    WorkspaceFiles(files: $state.pdfInbox, selection: $state.selectedPDF, pdf: true)
                    if let selected = state.selectedPDF, state.pdfInbox.contains(selected) {
                        DisclosureGroup("Preview · " + selected.lastPathComponent, isExpanded: $previewExpanded) { PDFReaderPanel(url: selected).padding(.top, 12) }
                    }
                }
                if category == .home && search.isEmpty && !history.entries.isEmpty {
                    HStack { Text("Pick up where you left off").font(.system(size: 15, weight: .semibold)); Spacer(); Button("View history") { state.selected = "history" }.buttonStyle(.borderless) }
                    ForEach(Array(history.entries.prefix(3))) { entry in
                        HStack(spacing: 14) {
                            Image(systemName: entry.output == nil ? "exclamationmark.circle" : "checkmark.circle").foregroundStyle(entry.output == nil ? .secondary : preferences.accent)
                            VStack(alignment: .leading, spacing: 4) {
                                Text(URL(fileURLWithPath: entry.input).lastPathComponent).font(.system(size: 12, weight: .medium)).lineLimit(1)
                                Text(entry.tool + " · " + entry.result).font(.caption).foregroundStyle(.secondary)
                            }
                            Spacer()
                            if let path = entry.output {
                                Button("Show file") { NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: path)]) }
                                    .disabled(!FileManager.default.fileExists(atPath: path))
                            }
                        }.padding(16).studioCard()
                    }
                }
                Label("Image, PDF and GIF processing stays on your Mac.", systemImage: "lock.shield").font(.caption).foregroundStyle(.secondary).padding(.top, 4)
            }.padding(30).frame(maxWidth: 1180).frame(maxWidth: .infinity)
        }.background(StudioBackground())
    }
    private func compactToolCard(_ tool: ToolTile) -> some View {
        Button { open(tool) } label: {
            VStack(spacing: 12) {
                ColorfulToolIcon(symbol: tool.icon)
                Text(tool.title).font(.system(size: 13, weight: .semibold)).foregroundStyle(.primary)
                if tool.id == "enhance" { Text("Coming Soon").font(.caption2.weight(.semibold)).foregroundStyle(.secondary) }
            }.frame(maxWidth: .infinity, minHeight: 104).padding(12).contentShape(Rectangle()).studioCard()
        }.buttonStyle(StudioButtonStyle()).disabled(tool.id == "enhance").opacity(tool.id == "enhance" ? 0.5 : 1).fastHelp(tool.id == "enhance" ? "Image Enhancer · Coming Soon" : tool.detail)
            .contextMenu {
                Button(preferences.favoriteTools.contains(tool.id) ? "Remove favorite" : "Add favorite") { preferences.toggleFavorite(tool.id) }
            }
    }
    private func imagePreview(_ selected: URL) -> some View {
        VStack(spacing: 12) {
            HStack {
                Text(selected.lastPathComponent).font(.system(size: 13, weight: .semibold)).lineLimit(1).truncationMode(.middle)
                Text("\(state.imageInbox.count) image\(state.imageInbox.count == 1 ? "" : "s")").font(.caption).foregroundStyle(.secondary)
                Spacer()
                Button(action: chooseImages) { Label("Add images", systemImage: "plus") }.labelStyle(.iconOnly).fastHelp("Add images or choose a video")
                Button {
                    state.imageInbox.removeAll { $0 == selected }; state.selectedImage = state.imageInbox.first
                } label: { Label("Remove image", systemImage: "xmark") }.labelStyle(.iconOnly).fastHelp("Remove this image from the workspace")
            }.buttonStyle(.borderless)
            ImageInboxPreview(url: selected).id(selected).frame(maxWidth: .infinity).frame(height: 230)
            if state.imageInbox.count > 1 {
                ScrollView(.horizontal) {
                    HStack(spacing: 8) {
                        ForEach(state.imageInbox, id: \.self) { url in
                            Button { state.selectedImage = url } label: {
                                Text(url.lastPathComponent).font(.caption).lineLimit(1).frame(maxWidth: 160).padding(8)
                                    .background(url == selected ? preferences.accent.opacity(0.16) : Color.primary.opacity(0.04), in: RoundedRectangle(cornerRadius: 7))
                            }.buttonStyle(.plain).fastHelp(url.lastPathComponent).accessibilityAddTraits(url == selected ? .isSelected : [])
                        }
                    }
                }
            }
        }.padding(16).studioCard()
            .dropDestination(for: URL.self) { urls, _ in
                let files = urls.filter(\.isFileURL); guard !files.isEmpty else { return false }; addImages(files); return true
            }
    }
    private var featuredGIF: some View {
        HStack(spacing: 24) {
            VStack(alignment: .leading, spacing: 14) {
                Text("NEW IN WIZLAB").font(.system(size: 10, weight: .bold)).tracking(1.6).foregroundStyle(preferences.accent)
                Text("Big moments.\nSmall, shareable loops.").font(.system(size: 26, weight: .bold)).tracking(-0.6)
                Text("Create a GIF from your video, right on your Mac.").font(.system(size: 12)).foregroundStyle(.secondary)
                Button { state.selected = "gif" } label: { Label("Make a GIF", systemImage: "arrow.right") }.buttonStyle(StudioPrimaryButton())
            }
            Spacer(minLength: 0)
            ZStack {
                RoundedRectangle(cornerRadius: 18).fill(preferences.accent.opacity(0.07)).frame(width: 145, height: 120).rotationEffect(.degrees(-12)).offset(x: -12, y: 6)
                RoundedRectangle(cornerRadius: 18).fill(preferences.accent.opacity(0.13)).frame(width: 145, height: 120).rotationEffect(.degrees(7)).offset(x: 8, y: -4)
                VStack(spacing: 10) {
                    Image(systemName: "play.rectangle.on.rectangle").font(.system(size: 42, weight: .light))
                    Text("GIF").font(.system(size: 12, weight: .bold, design: .monospaced)).tracking(4)
                }.foregroundStyle(preferences.accent).frame(width: 145, height: 120).background(.regularMaterial, in: RoundedRectangle(cornerRadius: 18))
            }.frame(width: 180, height: 150).accessibilityHidden(true)
        }.padding(28).frame(maxWidth: .infinity, alignment: .leading).studioCard()
    }
    private func toolCard(_ tool: ToolTile) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text(tool.id == "gif" ? "NEW · GIF" : tool.category == .pdf ? "PDF" : "IMAGE")
                    .font(.system(size: 9, weight: .bold)).tracking(1.2).foregroundStyle(tool.id == "gif" ? preferences.accent : .secondary)
                Spacer()
                Button { preferences.toggleFavorite(tool.id) } label: {
                    Image(systemName: preferences.favoriteTools.contains(tool.id) ? "star.fill" : "star")
                        .foregroundStyle(preferences.favoriteTools.contains(tool.id) ? preferences.accent : .secondary).padding(7).contentShape(Rectangle())
                }.buttonStyle(.plain).accessibilityLabel("Favorite " + tool.title)
                    .fastHelp(preferences.favoriteTools.contains(tool.id) ? "Remove favorite" : "Add favorite")
            }.padding(.horizontal, 18).padding(.top, 9)
            Button { open(tool) } label: {
                HStack(alignment: .top, spacing: 16) {
                    ColorfulToolIcon(symbol: tool.icon)
                    VStack(alignment: .leading, spacing: 7) {
                        Text(tool.title).font(.system(size: 16, weight: .semibold)).foregroundStyle(.primary)
                        Text(tool.detail).font(.system(size: 12)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                        HStack(spacing: 6) { Text("Open tool"); Image(systemName: "arrow.right") }.font(.system(size: 11, weight: .semibold)).foregroundStyle(preferences.accent).padding(.top, 5)
                    }
                    Spacer(minLength: 0)
                }.frame(maxWidth: .infinity, minHeight: 100, alignment: .topLeading).padding(18).contentShape(Rectangle())
            }.buttonStyle(StudioButtonStyle())
        }.studioCard()
    }
    func open(_ tool: ToolTile) {
        guard tool.id != "enhance" else { return }
        if category == .image, !state.imageInbox.isEmpty {
            if tool.id == "splitter", let first = state.selectedImage ?? state.imageInbox.first { splitter.load(first) }
            if tool.id == "raw", !converter.busy { converter.files = []; converter.load(state.imageInbox) }
            if tool.id == "image-compressor", !compressors.image.busy { compressors.image.files = []; compressors.image.add(state.imageInbox) }
            if tool.id == "enhance", !enhancer.busy, let first = state.selectedImage ?? state.imageInbox.first {
                enhancer.load(first)
                if enhancer.sourceURL == first { enhancer.batchFiles = Array(([first] + state.imageInbox.filter { $0 != first }).prefix(50)) }
            }
        }
        if tool.id == "image-compressor" { state.compressorCategory = "Image"; state.selected = "compressor" }
        else {
            if category == .pdf, tool.id.hasPrefix("pdf:"), tool.id != "pdf:Images to PDF" {
                state.pendingPDFInputs = state.pdfInbox
            }
            state.selected = tool.id
        }
    }
    func choosePDFs() {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = true
        panel.allowedContentTypes = [.pdf]
        if panel.runModal() == .OK { state.addPDFs(panel.urls) }
    }
    func chooseImages() {
        let panel = NSOpenPanel(); panel.allowsMultipleSelection = true; panel.allowedContentTypes = ConverterEngine.readableTypes + [.movie]
        if panel.runModal() == .OK { addImages(panel.urls) }
    }
    func addImages(_ urls: [URL]) {
        if let video = urls.first(where: { $0.isFileURL && UTType(filenameExtension: $0.pathExtension)?.conforms(to: .movie) == true }) {
            gif.load(video); state.selected = "gif"
        }
        var firstAdded: URL?
        for url in urls where url.isFileURL && !state.imageInbox.contains(url) {
            let type = UTType(filenameExtension: url.pathExtension)
            if type?.conforms(to: .image) == true { state.imageInbox.append(url); if firstAdded == nil { firstAdded = url } }
        }
        if let firstAdded { state.selectedImage = firstAdded }
        else if state.selectedImage == nil { state.selectedImage = state.imageInbox.first }
    }
    func categoryCard(_ title: String, subtitle: String, icon: String, id: String) -> some View {
        Button { state.selected = id } label: {
            HStack(spacing: 18) {
                ColorfulToolIcon(symbol: icon)
                VStack(alignment: .leading, spacing: 6) { Text(title).font(.title3.weight(.semibold)).foregroundStyle(.primary); Text(subtitle).font(.caption).foregroundStyle(.secondary) }
                Spacer(); Image(systemName: "arrow.right").foregroundStyle(preferences.accent)
            }.padding(24).frame(maxWidth: .infinity, minHeight: 112).studioCard()
        }.buttonStyle(StudioButtonStyle())
    }
}

struct WorkspaceFiles: View {
    @Binding var files: [URL]
    @Binding var selection: URL?
    let pdf: Bool
    @EnvironmentObject private var preferences: AppPreferences
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                Label("Selected files", systemImage: "tray.full").font(.headline)
                Text("\(files.count)").font(.caption.monospacedDigit()).padding(.horizontal, 8).padding(.vertical, 3).background(preferences.accent.opacity(0.13), in: Capsule())
                Spacer()
                Button("Clear selection") { files = []; selection = nil }.font(.caption)
            }
            ScrollView {
                LazyVStack(spacing: 6) {
                    ForEach(Array(files.enumerated()), id: \.element) { index, url in
                        HStack(spacing: 8) {
                            Button { selection = url } label: {
                                HStack(spacing: 10) {
                                    Text(String(index + 1)).font(.caption.monospacedDigit()).foregroundStyle(.secondary).frame(width: 20)
                                    Image(systemName: pdf ? "doc.text" : "photo").foregroundStyle(preferences.accent)
                                    VStack(alignment: .leading, spacing: 3) {
                                        Text(url.lastPathComponent).font(.system(size: 12, weight: .medium)).lineLimit(1).truncationMode(.middle)
                                        Text(fileDetails(url)).font(.system(size: 10)).foregroundStyle(.secondary)
                                    }
                                    Spacer()
                                }.contentShape(Rectangle())
                            }.buttonStyle(.plain).fastHelp(url.path)
                            Button { move(url, by: -1) } label: { Image(systemName: "chevron.up") }.disabled(index == 0).fastHelp("Move up").accessibilityLabel("Move up " + url.lastPathComponent)
                            Button { move(url, by: 1) } label: { Image(systemName: "chevron.down") }.disabled(index == files.count - 1).fastHelp("Move down").accessibilityLabel("Move down " + url.lastPathComponent)
                            Button {
                                files.removeAll { $0 == url }
                                if selection == url { selection = files.first }
                            } label: { Image(systemName: "xmark") }.fastHelp("Remove from selection").accessibilityLabel("Remove " + url.lastPathComponent)
                        }.buttonStyle(.borderless).padding(10)
                            .background(selection == url ? preferences.accent.opacity(0.10) : Color.primary.opacity(0.025), in: RoundedRectangle(cornerRadius: 9))
                    }
                }
            }.frame(height: min(CGFloat(files.count) * 58, 232))
            Text(pdf ? "Merge uses this order. Removing a selection keeps the original file." : "Your selection is shared with the tool you open next.").font(.caption).foregroundStyle(.secondary)
        }.padding(20).studioCard().animation(reduceMotion ? nil : .easeInOut(duration: 0.18), value: files)
    }
    private func move(_ url: URL, by delta: Int) {
        guard let index = files.firstIndex(of: url), files.indices.contains(index + delta) else { return }
        files.swapAt(index, index + delta)
    }
    private func fileDetails(_ url: URL) -> String {
        let size = (try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
        return url.pathExtension.uppercased() + " · " + ByteCountFormatter.string(fromByteCount: Int64(size), countStyle: .file)
    }
}

struct SettingsView: View {
    @EnvironmentObject var preferences: AppPreferences
    @Environment(\.colorScheme) private var scheme
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 26) {
                StudioHeading(title: "Settings", subtitle: "Make WizLab look and work the way you like.", icon: "slider.horizontal.3")
                VStack(alignment: .leading, spacing: 18) {
                    Text("Appearance").font(.headline)
                    HStack(spacing: 14) {
                        appearanceOption("Light", symbol: "sun.max", dark: false)
                        appearanceOption("Dark", symbol: "moon", dark: true)
                        appearanceOption("System", symbol: "desktopcomputer", dark: scheme == .dark)
                    }
                    Text("Choose your accent").font(.subheadline.weight(.medium))
                    HStack(spacing: 12) {
                        ForEach(StudioPalette.presets, id: \.light) { preset in
                            Button { preferences.accentHex = preset.light } label: {
                                VStack(spacing: 8) {
                                    Circle().fill(Color(hex: scheme == .dark ? preset.dark : preset.light)).frame(width: 32, height: 32)
                                        .overlay { if preferences.accentHex == preset.light { Image(systemName: "checkmark").font(.caption.bold()).foregroundStyle(scheme == .dark ? .black : .white) } }
                                    Text(preset.name).font(.system(size: 10)).foregroundStyle(.secondary)
                                }.frame(width: 58).padding(.vertical, 8)
                            }.buttonStyle(StudioButtonStyle()).accessibilityLabel(preset.name + " accent")
                        }
                    }
                    Text("Accents become brighter in Dark mode and deeper in Light mode.").font(.caption).foregroundStyle(.secondary)
                }.padding(24).studioCard()
                VStack(alignment: .leading, spacing: 18) {
                    Text("Output Settings").font(.headline)
                    HStack { Label(preferences.outputFolder.path, systemImage: "folder").lineLimit(1).truncationMode(.middle); Spacer(); Button("Choose Folder…", action: preferences.chooseFolder) }
                    HStack { Text("Filename suffix"); TextField("_WizLab", text: $preferences.outputSuffix).textFieldStyle(.roundedBorder).frame(width: 190) }
                    Picker("Default image format", selection: $preferences.defaultImageFormat) { Text("PNG").tag("PNG"); Text("JPEG").tag("JPEG") }
                    Toggle("Replace an existing file with the same name", isOn: $preferences.replaceExisting).toggleStyle(.switch)
                    Text(preferences.replaceExisting ? "An existing output file with the same name will be replaced." : "A number is added when an output filename already exists.").font(.caption).foregroundStyle(.secondary)
                }.padding(24).studioCard()
                VStack(alignment: .leading, spacing: 18) {
                    Text("Default Compression Quality").font(.headline)
                    HStack { Text("Image JPEG quality"); Slider(value: $preferences.imageQuality, in: 0.1...1, step: 0.05); Text("\(Int(preferences.imageQuality * 100))%").monospacedDigit().frame(width: 45) }
                    Picker("PDF quality", selection: $preferences.pdfScreen) { Text("Balanced · smaller").tag(true); Text("Higher quality").tag(false) }
                }.padding(24).studioCard()
                Label("PDF and image processing stays on your Mac. Media Downloader uses the internet to fetch videos.", systemImage: "lock.shield").font(.caption).foregroundStyle(.secondary)
            }.padding(36).frame(maxWidth: 920).frame(maxWidth: .infinity)
        }.background(StudioBackground())
    }
    private func appearanceOption(_ name: String, symbol: String, dark: Bool) -> some View {
        Button { preferences.appearance = name } label: {
            VStack(spacing: 12) {
                HStack(spacing: 8) {
                    VStack(spacing: 5) {
                        Capsule().fill(preferences.accent).frame(width: 22, height: 4)
                        Capsule().fill(Color.gray.opacity(0.3)).frame(width: 22, height: 4)
                        Capsule().fill(Color.gray.opacity(0.3)).frame(width: 22, height: 4)
                        Spacer()
                    }.padding(9).frame(width: 40).background(dark ? Color(white: 0.16) : Color(white: 0.94))
                    VStack(alignment: .leading, spacing: 8) {
                        Capsule().fill(dark ? Color.white.opacity(0.6) : Color.black.opacity(0.3)).frame(width: 50, height: 5)
                        HStack(spacing: 6) {
                            RoundedRectangle(cornerRadius: 4).fill(preferences.accent.opacity(0.3))
                            RoundedRectangle(cornerRadius: 4).fill(preferences.accent.opacity(0.15))
                        }
                    }.padding(.vertical, 12).padding(.trailing, 10)
                }.frame(height: 75).background(dark ? Color(hex: "#202226") : .white, in: RoundedRectangle(cornerRadius: 8))
                    .clipShape(RoundedRectangle(cornerRadius: 8)).overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Color.gray.opacity(0.2))).accessibilityHidden(true)
                HStack {
                    Label(name, systemImage: symbol).font(.system(size: 12, weight: .medium))
                    Spacer()
                    Image(systemName: preferences.appearance == name ? "checkmark.circle.fill" : "circle")
                        .foregroundStyle(preferences.appearance == name ? preferences.accent : .secondary)
                }
            }.padding(12).background(preferences.appearance == name ? preferences.accent.opacity(0.06) : .clear, in: RoundedRectangle(cornerRadius: 12))
                .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(preferences.appearance == name ? preferences.accent : .clear, lineWidth: 1.5))
        }.buttonStyle(.plain).accessibilityLabel(name + " appearance").accessibilityAddTraits(preferences.appearance == name ? .isSelected : [])
    }
}

struct HistoryView: View {
    @State private var confirmingClear = false
    @State private var search = ""
    @State private var filter = "All"
    @EnvironmentObject var history: HistoryStore
    @EnvironmentObject var state: UtilityState
    @EnvironmentObject var preferences: AppPreferences
    @EnvironmentObject var compressors: CompressorStore
    @EnvironmentObject var converter: RawModel
    @EnvironmentObject var splitter: Model
    @EnvironmentObject var enhancer: EnhanceModel
    @EnvironmentObject var gif: VideoGIFModel
    private var visibleEntries: [HistoryEntry] {
        history.entries.filter { entry in
            (filter == "All" || (filter == "Saved" ? entry.output != nil : entry.output == nil)) &&
            (search.isEmpty || (entry.tool + " " + URL(fileURLWithPath: entry.input).lastPathComponent + " " + entry.result).localizedCaseInsensitiveContains(search))
        }
    }
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 22) {
                StudioHeading(title: "History", subtitle: "Your recent results, saved on this Mac.", icon: "clock.arrow.circlepath")
                HStack(spacing: 14) {
                    Image(systemName: "magnifyingglass").foregroundStyle(.secondary)
                    TextField("Find a file or tool…", text: $search).textFieldStyle(.plain)
                    if !search.isEmpty { Button { search = "" } label: { Image(systemName: "xmark.circle.fill") }.buttonStyle(.plain).fastHelp("Clear history search").accessibilityLabel("Clear history search") }
                    Picker("Status", selection: $filter) { Text("All").tag("All"); Text("Saved").tag("Saved"); Text("Needs attention").tag("Attention") }.labelsHidden().frame(width: 150)
                }.padding(16).studioCard()
                HStack(spacing: 18) {
                    Label("\(history.entries.filter { $0.output != nil }.count) saved", systemImage: "checkmark.circle").foregroundStyle(.green)
                    Label("\(history.entries.filter { $0.output == nil }.count) need attention", systemImage: "exclamationmark.circle").foregroundStyle(.secondary)
                    Spacer()
                    Text("Showing \(visibleEntries.count)").foregroundStyle(.secondary)
                }.font(.caption)
                HStack { Text("\(history.entries.count) records").font(.caption).foregroundStyle(.secondary); Spacer(); if !history.entries.isEmpty { Button("Export Report") { CSVReport.export(name: "WizLab History", rows: [["Date", "Tool", "Input", "Output", "Status", "Before bytes", "After bytes"]] + history.entries.map { [ISO8601DateFormatter().string(from: $0.date), $0.tool, $0.input, $0.output ?? "", $0.result, String($0.before), String($0.after)] }) }; Button("Clear History", role: .destructive) { confirmingClear = true } } }
                if history.entries.isEmpty { ContentUnavailableView("No history yet", systemImage: "clock", description: Text("Completed tools will appear here.")) }
                else if visibleEntries.isEmpty { ContentUnavailableView.search(text: search) }
                LazyVStack(spacing: 10) {
                ForEach(visibleEntries) { item in
                    HStack(spacing: 14) {
                        Image(systemName: item.output == nil ? "exclamationmark.circle" : "checkmark.circle.fill").foregroundStyle(item.output == nil ? Color.secondary : Color.green)
                        VStack(alignment: .leading, spacing: 5) { Text(item.tool).font(.headline); Text(URL(fileURLWithPath: item.input).lastPathComponent + " · " + item.result).font(.caption).foregroundStyle(.secondary).lineLimit(1); Text(item.date.formatted(date: .abbreviated, time: .shortened)).font(.caption2).foregroundStyle(.tertiary) }
                        Spacer()
                        if let path = item.output { Button("Show") { NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: path)]) }.disabled(!FileManager.default.fileExists(atPath: path)) }
                        Button(item.tool == "Image Splitter" || item.tool == "AI Enhance" ? "Reopen" : "Repeat") { repeatOperation(item) }.disabled(item.tool == "AI Enhance" || !FileManager.default.fileExists(atPath: item.input) || converter.busy || enhancer.busy)
                        Button { history.remove(item.id) } label: { Image(systemName: "trash") }.fastHelp("Remove record")
                    }.padding(17).studioCard()
                }
                }
            }.padding(36).frame(maxWidth: 980).frame(maxWidth: .infinity)
        }.background(StudioBackground())
            .confirmationDialog("Clear all history?", isPresented: $confirmingClear) { Button("Clear History", role: .destructive) { history.clear() } } message: { Text("This removes the records. Your files stay in place.") }
    }
    private func repeatOperation(_ entry: HistoryEntry) {
        let input = URL(fileURLWithPath: entry.input)
        guard FileManager.default.fileExists(atPath: input.path) else { return }
        switch entry.tool {
        case "Video to GIF":
            gif.load(input, restoring: entry.settings); state.selected = "gif"
        case "Compress Images":
            compressors.image.files = []; compressors.image.add([input]); state.compressorCategory = "Image"; state.selected = "compressor"
            compressors.image.format = entry.settings?["format"] ?? "Auto"
            compressors.image.maxEdge = Int(entry.settings?["edge"] ?? "") ?? 0
            compressors.image.start(policy: preferences.policy, quality: Double(entry.settings?["quality"] ?? "") ?? preferences.imageQuality, screen: preferences.pdfScreen, history: history)
        case "Compress PDF":
            compressors.pdf.files = []; compressors.pdf.add([input]); state.compressorCategory = "PDF"; state.selected = "compressor"
            compressors.pdf.start(policy: preferences.policy, quality: preferences.imageQuality, screen: entry.settings?["screen"] == "true", history: history)
        case "Image Converter":
            converter.files = []; converter.load([input]); state.selected = "raw"
            converter.format = entry.settings?["format"] ?? converter.format
            converter.quality = Double(entry.settings?["quality"] ?? "") ?? converter.quality
            converter.edge = Int(entry.settings?["edge"] ?? "") ?? converter.edge
            converter.convert(policy: preferences.policy, history: history)
        case "PDF Workspace":
            state.pdfWorkspace.add([URL(fileURLWithPath: entry.output ?? entry.input)]); state.selected = "pdf"
        case "Image Splitter":
            splitter.load(input); state.selected = "splitter"
        case "AI Enhance":
            return // Coming Soon: keep history, but do not start an enhancement.
        default:
            if let _ = ImageAction(rawValue: entry.tool) { state.pendingImageReplay = entry; state.selected = "image:" + entry.tool }
            else if PDFAction(rawValue: entry.tool) != nil { state.pendingPDFReplay = entry; state.selected = "pdf:" + entry.tool }
        }
    }
}

struct ImageInboxPreview: View {
    let url: URL
    @State private var image: NSImage?
    @State private var failed = false
    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 10).fill(Color.primary.opacity(0.035))
            if let image {
                Image(nsImage: image).resizable().scaledToFit().padding(8).accessibilityLabel("Preview of " + url.lastPathComponent)
            } else if failed {
                Label("Preview unavailable — choose a tool to continue", systemImage: "photo.badge.exclamationmark").font(.caption).foregroundStyle(.secondary)
            } else { ProgressView("Loading preview…") }
        }.task(id: url) {
            image = nil; failed = false
            let result = await Task.detached(priority: .userInitiated) { try? ConverterEngine.decode(url, edge: 1400) }.value
            guard !Task.isCancelled else { return }
            if let result { image = NSImage(cgImage: result, size: .zero) } else { failed = true }
        }
    }
}


enum OverviewFileKind {
    case pdf, image, video
    static func detect(_ url: URL) -> OverviewFileKind? {
        guard url.isFileURL, let type = UTType(filenameExtension: url.pathExtension) else { return nil }
        if type.conforms(to: .pdf) { return .pdf }
        if type.conforms(to: .image) { return .image }
        if type.conforms(to: .movie) { return .video }
        return nil
    }
}

struct OverviewView: View {
    @EnvironmentObject var state: UtilityState
    @EnvironmentObject var history: HistoryStore
    @EnvironmentObject var gif: VideoGIFModel
    @State private var message: String?
    var recentFiles: [URL] {
        var seen = Set<URL>()
        return history.entries.compactMap { item in
            let output = item.output.map { URL(fileURLWithPath: $0) }
            let original = URL(fileURLWithPath: item.input)
            let url = output.flatMap { FileManager.default.fileExists(atPath: $0.path) ? $0 : nil } ?? original
            guard FileManager.default.fileExists(atPath: url.path), OverviewFileKind.detect(url) != nil, seen.insert(url).inserted else { return nil }
            return url
        }.prefix(5).map { $0 }
    }
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 26) {
                VStack(alignment: .leading, spacing: 8) {
                    Text("What are we making today?").font(.system(size: 28, weight: .bold))
                    Text("Drop a file. Choose a tool. Get it done.").foregroundStyle(.secondary)
                }
                StudioDropArea(title: "Drop your files here", detail: "PDFs · Images · Videos", symbol: "square.and.arrow.down", buttonTitle: "Choose files", choose: choose, add: route)
                    .padding(.vertical, 16)
                if let message { Text(message).font(.caption).foregroundStyle(.secondary) }
                HStack(spacing: 16) {
                    shortcut("PDF Tools", "doc.richtext", "pdf")
                    shortcut("Image Tools", "photo.stack", "image")
                    shortcut("Media Downloader", "arrow.down.circle", "downloader")
                }
                VStack(alignment: .leading, spacing: 14) {
                    HStack {
                        Text("Recent files").font(.headline)
                        Spacer()
                        Button { state.selected = "history" } label: { Label("View history", systemImage: "clock.arrow.circlepath") }.labelStyle(.iconOnly).fastHelp("View history")
                    }
                    if recentFiles.isEmpty {
                        Text("Files you work on will appear here.").font(.subheadline).foregroundStyle(.secondary).padding(.vertical, 12)
                    }
                    ForEach(recentFiles, id: \.self) { url in
                        Button { route([url]) } label: {
                            HStack(spacing: 12) {
                                Image(systemName: OverviewFileKind.detect(url) == .pdf ? "doc.text" : OverviewFileKind.detect(url) == .video ? "film" : "photo").frame(width: 24)
                                Text(url.lastPathComponent).lineLimit(1).truncationMode(.middle)
                                Spacer()
                                Image(systemName: "arrow.up.right").font(.caption)
                            }.padding(14).contentShape(Rectangle())
                        }.buttonStyle(StudioButtonStyle()).studioCard().fastHelp("Open " + url.lastPathComponent)
                    }
                }.padding(.top, 10)
                Label("Your files stay on your Mac", systemImage: "lock.shield").font(.caption).foregroundStyle(.secondary)
            }.padding(40).frame(maxWidth: 1020).frame(maxWidth: .infinity)
        }.background(StudioBackground())
    }
    private func shortcut(_ title: String, _ icon: String, _ destination: String) -> some View {
        Button { state.selected = destination } label: {
            VStack(spacing: 14) {
                ColorfulToolIcon(symbol: icon)
                Text(title).font(.system(size: 14, weight: .semibold)).foregroundStyle(.primary)
            }.frame(maxWidth: .infinity, minHeight: 145).studioCard().contentShape(Rectangle())
        }.buttonStyle(StudioButtonStyle())
    }
    func choose() {
        let panel = NSOpenPanel(); panel.allowsMultipleSelection = true
        panel.allowedContentTypes = ConverterEngine.readableTypes + [.pdf, .movie]
        if panel.runModal() == .OK { route(panel.urls) }
    }
    func route(_ urls: [URL]) {
        // Route one kind per drop; mixed selections remain explicit instead of silently hiding files.
        let accepted = urls.filter { OverviewFileKind.detect($0) != nil }
        guard let first = accepted.first, let kind = OverviewFileKind.detect(first) else { message = "Choose PDF, image or video files."; return }
        guard accepted.count == urls.count, accepted.allSatisfy({ OverviewFileKind.detect($0) == kind }) else {
            message = "Drop one file type at a time: PDFs, images, or a video."; return
        }
        if kind == .video && accepted.count > 1 { message = "Choose one video at a time for Video to GIF."; return }
        message = nil
        switch kind {
        case .pdf:
            state.pdfWorkspace.add(accepted); state.selected = "pdf"
        case .image:
            for url in accepted where !state.imageInbox.contains(url) { state.imageInbox.append(url) }
            state.selectedImage = first; state.selected = "image"
        case .video:
            gif.load(first); state.selected = "gif"
        }
    }
}
