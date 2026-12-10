import SwiftUI
import AppKit
import UniformTypeIdentifiers

@MainActor final class UtilityState: ObservableObject {
    @Published var selected = "home" {
        didSet {
            if selected == "pdf" || selected.hasPrefix("pdf:") { sidebarCollapsed = true }
            else { pdfFocus = false }
        }
    }
    @Published var sidebarCollapsed = true
    @Published var pdfFocus = false
    @Published var compressorCategory = "Image"
    @Published var pendingInput: URL?
    @Published var pdfInbox: [URL] = []
    @Published var imageInbox: [URL] = []
    @Published var selectedImage: URL?
    @Published var selectedPDF: URL?
    @Published var pendingPDFInputs: [URL] = []
    @Published var pendingPDFReplay: HistoryEntry?
    @Published var pendingImageReplay: HistoryEntry?
    let pdfWorkspace = PDFWorkspaceModel()
    private var pdfSessions: [PDFAction: PDFToolModel] = [:]
    func pdfSession(_ action: PDFAction) -> PDFToolModel {
        if let model = pdfSessions[action] { return model }
        let model = PDFToolModel(action); pdfSessions[action] = model; return model
    }
    var section: String {
        if selected.hasPrefix("pdf:") || selected == "pdf" || (selected == "compressor" && compressorCategory == "PDF") { return "pdf" }
        if selected.hasPrefix("image:") || ["image", "raw", "enhance", "gif", "splitter", "compressor"].contains(selected) { return "image" }
        return selected
    }
    var pageTitle: String {
        if let tool = ToolCatalog.all.first(where: { $0.id == selected }) { return tool.title }
        switch selected {
        case "home": return "Workspace"
        case "pdf": return "PDF Tools"
        case "image": return "Image Tools"
        case "downloader": return "Media Downloader"
        case "history": return "History"
        case "settings": return "Settings"
        case "compressor": return compressorCategory == "PDF" ? "Compress PDF" : "Compress Images"
        default: return "Image Tools"
        }
    }
    func addPDFs(_ urls: [URL]) {
        let accepted = urls.filter { $0.isFileURL && UTType(filenameExtension: $0.pathExtension)?.conforms(to: .pdf) == true }
        for url in accepted where !pdfInbox.contains(url) { pdfInbox.append(url) }
        if selectedPDF == nil { selectedPDF = accepted.first }
    }
}

/// Containers the Media Downloader can save, and the one-line note shown for each.
enum MediaFormats {
    static let video = ["MP4", "MOV", "MKV"]
    static let audio = ["MP3", "WAV"]
    static func saved(_ key: String, from values: [String], in defaults: UserDefaults = .standard) -> String {
        let value = defaults.string(forKey: key) ?? ""
        return values.contains(value) ? value : values[0]
    }
    static func summary(_ format: String) -> String {
        switch format {
        case "MOV": return "For QuickTime and Final Cut"
        case "MKV": return "Highest quality, any codec"
        case "MP3": return "Small file · 192 kbps"
        case "WAV": return "Uncompressed, for editing"
        default: return "Plays everywhere"
        }
    }
}

@MainActor final class DownloadModel: ObservableObject {
    @Published var link = ""
    /// Audio or video download; each remembers its own container.
    @Published var audio = UserDefaults.standard.bool(forKey: "downloader.audio") { didSet { UserDefaults.standard.set(audio, forKey: "downloader.audio") } }
    @Published var videoFormat = MediaFormats.saved("downloader.videoFormat", from: MediaFormats.video) { didSet { UserDefaults.standard.set(videoFormat, forKey: "downloader.videoFormat") } }
    @Published var audioFormat = MediaFormats.saved("downloader.audioFormat", from: MediaFormats.audio) { didSet { UserDefaults.standard.set(audioFormat, forKey: "downloader.audioFormat") } }
    /// The container handed to the download engine.
    var format: String { audio ? audioFormat : videoFormat }
    @Published var folder = FileManager.default.urls(for: .downloadsDirectory, in: .userDomainMask).first!
    @Published var busy = false
    @Published var progress = 0.0
    @Published var status = "Ready when you are."
    @Published var error: String?
    @Published var done = false
    @Published var processing = false
    @Published var details = ""
    @Published var engineVersion = ""
    var process: Process?
    var cancelled = false
    var python: String { FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent(".adzim_downloader/venv/bin/python").path }
    func paste() { if let text = NSPasteboard.general.string(forType: .string) { link = text.trimmingCharacters(in: .whitespacesAndNewlines) } }
    func choose() {
        let panel = NSOpenPanel(); panel.canChooseDirectories = true; panel.canChooseFiles = false; panel.canCreateDirectories = true; panel.directoryURL = folder
        if panel.runModal() == .OK, let url = panel.url { folder = url }
    }
    func start() {
        guard !busy else { return }
        let text = link.trimmingCharacters(in: .whitespacesAndNewlines)
        let detector = try? NSDataDetector(types: NSTextCheckingResult.CheckingType.link.rawValue)
        let value = detector?.firstMatch(in: text, range: NSRange(text.startIndex..., in: text))?.url?.absoluteString ?? text
        guard let url = URL(string: value), url.scheme == "https", url.user == nil, let host = url.host?.lowercased(), ["youtube.com", "youtu.be", "tiktok.com", "facebook.com", "fb.watch", "pinterest.com", "pin.it"].contains(where: { host == $0 || host.hasSuffix("." + $0) }) else { error = "Paste a valid HTTPS YouTube, TikTok, Facebook or Pinterest video link."; return }
        guard FileManager.default.isExecutableFile(atPath: python), FileManager.default.isExecutableFile(atPath: "/opt/homebrew/bin/ffmpeg") else { error = "The download engine from your original Adzim Downloader is missing. Restore that installation to use this tool."; return }
        guard let script = Bundle.main.url(forResource: "downloader", withExtension: "py") else { error = "The download component is missing. Reinstall this app."; return }
        let task = Process(); task.executableURL = URL(fileURLWithPath: python); task.arguments = ["-u", script.path, value, folder.path, format]
        var env = ProcessInfo.processInfo.environment; env["PYTHONDONTWRITEBYTECODE"] = "1"; task.environment = env
        let pipe = Pipe(); task.standardOutput = pipe; task.standardError = pipe
        busy = true; done = false; cancelled = false; processing = true; progress = 0; error = nil; details = ""; status = "Connecting to your link…"; process = task
        do { try task.run() } catch { busy = false; process = nil; self.error = error.localizedDescription; return }
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            var buffer = Data()
            while true {
                let chunk = pipe.fileHandleForReading.availableData
                if chunk.isEmpty { break }
                buffer.append(chunk)
                while let newline = buffer.firstIndex(of: 10) {
                    let line = buffer.subdata(in: 0..<newline); buffer.removeSubrange(0...newline)
                    if let object = try? JSONSerialization.jsonObject(with: line) as? [String: Any] {
                        let kind = object["kind"] as? String ?? ""
                        let message = object["message"] as? String ?? object["status"] as? String ?? ""
                        let value = object["value"] as? Double ?? 0
                        Task { @MainActor in self?.receive(kind: kind, message: message, value: value) }
                    }
                }
            }
            task.waitUntilExit()
            let code = task.terminationStatus
            Task { @MainActor in
                guard let self else { return }
                self.busy = false; self.process = nil; self.processing = false
                if self.cancelled { self.status = "Download cancelled."; self.done = false }
                else if code != 0 || !self.done { self.status = "Download could not be completed."; if self.error == nil { self.error = "This link could not be downloaded. Check the link and internet connection, then try again." } }
            }
        }
    }
    func receive(kind: String, message: String, value: Double) {
        guard !cancelled else { return }
        switch kind {
        case "progress": processing = false; progress = value; status = message
        case "processing": processing = true; status = message
        case "success": done = true; progress = 1; status = message
        case "error": error = message
        case "detail": details = String((details + message + "\n").suffix(6000))
        case "engine": engineVersion = message
        default: break
        }
    }
    func cancel() { cancelled = true; process?.interrupt(); status = "Cancelling…" }
}

struct DownloaderView: View {
    @EnvironmentObject var download: DownloadModel
    @EnvironmentObject var preferences: AppPreferences
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 28) {
                StudioHeading(title: "Media Downloader", subtitle: "A link becomes a file. Ready for your next project.", icon: "arrow.down.circle")
                HStack(spacing: 8) {
                    Label("YouTube", systemImage: "play.rectangle.fill")
                    Text("·").foregroundStyle(.tertiary)
                    Label("TikTok", systemImage: "music.note")
                    Text("·").foregroundStyle(.tertiary)
                    Label("Facebook Video & Reels", systemImage: "person.2.fill")
                    Text("·").foregroundStyle(.tertiary)
                    Label("Pinterest", systemImage: "pin.fill")
                }.font(.caption.weight(.medium)).foregroundStyle(.secondary)
                VStack(alignment: .leading, spacing: 22) {
                    Label("Add your link", systemImage: "link").font(.headline)
                    HStack(spacing: 12) {
                        TextField("Paste a YouTube, TikTok, Facebook or Pinterest link…", text: $download.link).textFieldStyle(.plain).padding(14).background(Color.primary.opacity(0.04), in: RoundedRectangle(cornerRadius: 10))
                        Button(action: download.paste) { Label("Paste", systemImage: "clipboard").padding(.vertical, 7) }
                    }
                    Text("Pinterest: paste a video Pin URL or pin.it share link. Image-only Pins and boards are not supported.").font(.caption).foregroundStyle(.secondary)
                    Divider()
                    Text("Choose your format").font(.headline)
                    // Side by side when there is room, stacked in narrow windows.
                    ViewThatFits(in: .horizontal) {
                        HStack(spacing: 14) { formatCards }
                        VStack(spacing: 12) { formatCards }
                    }
                    Divider()
                    HStack {
                        Image(systemName: "folder").font(.title2).foregroundStyle(preferences.accent).frame(width: 40)
                        VStack(alignment: .leading, spacing: 4) {
                            Text("Save to").font(.caption).foregroundStyle(.secondary)
                            Text(download.folder.lastPathComponent).fontWeight(.medium)
                            Text(download.folder.path).font(.caption).foregroundStyle(.secondary).lineLimit(1).truncationMode(.middle)
                        }
                        Spacer()
                        Button("Change…", action: download.choose)
                    }
                }.padding(28).background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 18)).overlay(RoundedRectangle(cornerRadius: 18).stroke(Color.primary.opacity(0.06))).disabled(download.busy)
                VStack(alignment: .leading, spacing: 14) {
                    HStack {
                        Label(download.status, systemImage: download.done ? "checkmark.circle.fill" : "arrow.down.circle").foregroundStyle(download.done ? Color.green : Color.secondary)
                        Spacer()
                        if download.busy && !download.processing { Text("\(Int(download.progress * 100))%").monospacedDigit() }
                    }.font(.subheadline)
                    if download.busy { if download.processing { ProgressView().controlSize(.small) } else { ProgressView(value: download.progress) } }
                    HStack {
                        if download.busy { Button("Cancel", action: download.cancel) }
                        if download.done { Button { NSWorkspace.shared.open(download.folder) } label: { Label("Open Folder", systemImage: "folder") } }
                        Spacer()
                        Button(action: download.start) { Label(download.busy ? "Downloading…" : "Download \(download.format)", systemImage: "arrow.down.to.line").fontWeight(.semibold).padding(.horizontal, 22).padding(.vertical, 9) }.buttonStyle(.borderedProminent).disabled(download.busy || download.link.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    }
                }
                HStack { Image(systemName: "lock.shield"); Text("Saved directly to your Mac.") }.font(.caption).foregroundStyle(.tertiary)
                if !download.engineVersion.isEmpty { Text(download.engineVersion).font(.caption2).foregroundStyle(.secondary) }
                if !download.details.isEmpty { DisclosureGroup("Download details") { Text(download.details).font(.system(.caption, design: .monospaced)).textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading) } }
            }.padding(40).frame(maxWidth: 880).frame(maxWidth: .infinity)
        }.background(StudioBackground())
            .alert("Unable to download", isPresented: Binding(get: { download.error != nil }, set: { if !$0 { download.error = nil } })) { Button("OK") { download.error = nil } } message: { Text(download.error ?? "") }
    }
    @ViewBuilder var formatCards: some View {
        formatCard(audio: false, title: "Video", icon: "play.rectangle", formats: MediaFormats.video, selection: $download.videoFormat)
        formatCard(audio: true, title: "Audio", icon: "waveform", formats: MediaFormats.audio, selection: $download.audioFormat)
    }
    /// A Video or Audio card: clicking it picks that kind, and its dropdown picks the container.
    func formatCard(audio: Bool, title: String, icon: String, formats: [String], selection: Binding<String>) -> some View {
        let chosen = download.audio == audio
        let choose = { withAnimation(reduceMotion ? nil : .easeOut(duration: 0.18)) { download.audio = audio } }
        return HStack(spacing: 12) {
            Button(action: choose) {
                HStack(spacing: 14) {
                    Image(systemName: icon).font(.system(size: 26)).foregroundStyle(preferences.accent).frame(width: 34)
                    VStack(alignment: .leading, spacing: 5) {
                        Text(title).font(.headline).lineLimit(1).fixedSize()
                        Text(MediaFormats.summary(selection.wrappedValue)).font(.caption).foregroundStyle(.secondary).lineLimit(1).fixedSize()
                    }.layoutPriority(1)
                    Spacer(minLength: 4)
                }.contentShape(Rectangle())
            }.buttonStyle(.plain).accessibilityLabel("\(title), \(selection.wrappedValue)")
            Picker("\(title) format", selection: Binding(get: { selection.wrappedValue }, set: { selection.wrappedValue = $0; choose() })) {
                ForEach(formats, id: \.self) { Text($0).tag($0) }
            }.labelsHidden().pickerStyle(.menu).fixedSize().help("\(title) format: \(formats.joined(separator: ", "))")
            Button(action: choose) {
                Image(systemName: chosen ? "checkmark.circle.fill" : "circle").foregroundStyle(chosen ? preferences.accent : Color.secondary.opacity(0.4))
            }.buttonStyle(.plain).accessibilityHidden(true)
        }.padding(20).frame(maxWidth: .infinity).background(chosen ? preferences.accent.opacity(0.07) : Color.primary.opacity(0.025), in: RoundedRectangle(cornerRadius: 12)).overlay(RoundedRectangle(cornerRadius: 12).stroke(chosen ? preferences.accent.opacity(0.6) : Color.primary.opacity(0.07)))
    }
}

struct UtilityView: View {
    @EnvironmentObject var state: UtilityState
    @EnvironmentObject var compressors: CompressorStore
    @EnvironmentObject var preferences: AppPreferences
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.colorScheme) private var scheme
    @Namespace private var navigation
    var body: some View {
        HStack(spacing: 0) {
            if !state.pdfFocus {
                sidebar.frame(width: 70)
                    .background(scheme == .dark ? Color(hex: "#1D1F23") : .white.opacity(0.9))
                Divider()
            }
            VStack(spacing: 0) {
                if !state.pdfFocus && state.section != "pdf" { workspaceToolbar; Divider() }
            Group {
                    if state.selected == "home" { OverviewView() }
                    else if state.selected == "pdf" { PDFWorkspaceView(model: state.pdfWorkspace) }
                    else if state.selected == "image" { ToolHubView(category: .image) }
                    else if state.selected.hasPrefix("pdf:") {
                        PDFWorkspaceView(model: state.pdfWorkspace)
                    }
                    else if state.selected.hasPrefix("image:") { ImageToolView(action: ImageAction(rawValue: String(state.selected.dropFirst(6))) ?? .resize).id(state.selected) }
                    else if state.selected == "splitter" { ContentView() }
                    else if state.selected == "compressor" { FileCompressorView(image: compressors.image, pdf: compressors.pdf) }
                    else if state.selected == "downloader" { DownloaderView().frame(maxWidth: .infinity, maxHeight: .infinity) }
                    else if state.selected == "enhance" { ContentUnavailableView("Image Enhancer", systemImage: "sparkles", description: Text("Coming Soon")) }
                    else if state.selected == "raw" { RawConverterView().frame(maxWidth: .infinity, maxHeight: .infinity) }
                    else if state.selected == "gif" { VideoGIFView() }
                    else if state.selected == "history" { HistoryView() }
                    else { SettingsView() }
            }.frame(maxWidth: .infinity, maxHeight: .infinity)
                .transition(.opacity)
                .animation(reduceMotion ? nil : .easeInOut(duration: 0.18), value: state.selected)
            }
        }.fastTooltips().frame(minWidth: 1100, minHeight: 720).background(StudioBackground()).tint(preferences.accent).preferredColorScheme(preferences.appearance == "System" ? nil : preferences.appearance == "Dark" ? .dark : .light)
    }
    private var sidebar: some View {
        VStack(alignment: .leading, spacing: 20) {
            HStack(spacing: 10) {
                Image(nsImage: NSImage(named: "StudioIcon") ?? NSImage(named: NSImage.applicationIconName)!).resizable().scaledToFit().frame(width: 36, height: 36)
            }.padding(.vertical, 14).fastHelp("WizLab 2.4.19 · by Adzim")
            nav("home", "Overview", "house")
            nav("pdf", "PDF Tools", "doc.richtext")
            nav("image", "Image Tools", "photo.stack")
            nav("downloader", "Media Downloader", "arrow.down.circle")
            Divider()
            nav("history", "History", "clock.arrow.circlepath")
            nav("settings", "Settings", "slider.horizontal.3")
            Spacer()
        }.padding(12)
    }
    func nav(_ id: String, _ title: String, _ icon: String) -> some View {
        Button { state.selected = id } label: {
            HStack(spacing: 10) {
                Image(systemName: icon).font(.system(size: 17)).frame(width: 22)
            }.padding(.horizontal, 10).padding(.vertical, 10)
                .frame(maxWidth: .infinity, alignment: .center)
                .background(state.section == id ? preferences.accent.opacity(0.14) : Color.clear, in: RoundedRectangle(cornerRadius: 10))
                .foregroundStyle(state.section == id ? .primary : .secondary)
        }.buttonStyle(.plain).fastHelp(title, trailing: true).accessibilityLabel(title)
    }
    private var workspaceToolbar: some View {
        HStack(spacing: 10) {
            if state.section != state.selected {
                Button { state.selected = state.section } label: { Image(systemName: "chevron.left") }
                    .fastHelp("Back to tools").accessibilityLabel("Back to tools")
                Text(state.section == "pdf" ? "PDF Tools" : "Image Tools").foregroundStyle(.secondary)
                Image(systemName: "chevron.right").font(.system(size: 9)).foregroundStyle(.tertiary)
            }
            Text(state.pageTitle).fontWeight(.semibold)
            Spacer()
            Button { NSWorkspace.shared.open(preferences.outputFolder) } label: {
                Label("Output folder", systemImage: "folder")
            }.labelStyle(.iconOnly).fastHelp("Open output folder · " + preferences.outputFolder.path).accessibilityLabel("Open output folder")
            Button { state.selected = "settings" } label: { Image(systemName: "slider.horizontal.3") }
                .fastHelp("Workspace settings").accessibilityLabel("Workspace settings")
        }.font(.system(size: 12)).buttonStyle(.borderless).padding(.horizontal, 30).frame(height: 54).background(.bar)
    }
}

@MainActor final class CompressorStore: ObservableObject {
    let image = CompressorModel(pdf: false)
    let pdf = CompressorModel(pdf: true)
}

#if !TESTING
@main struct UtilityApp: App {
    @StateObject var model = Model()
    @StateObject var download = DownloadModel()
    @StateObject var raw = RawModel()
    @StateObject var enhance = EnhanceModel()
    @StateObject var gif = VideoGIFModel()
    @StateObject var state = UtilityState()
    @StateObject var compressors = CompressorStore()
    @StateObject var preferences = AppPreferences()
    @StateObject var history = HistoryStore()
    var body: some Scene {
        Window("WizLab", id: "main") { UtilityView().environmentObject(model).environmentObject(download).environmentObject(raw).environmentObject(enhance).environmentObject(gif).environmentObject(state).environmentObject(compressors).environmentObject(preferences).environmentObject(history) }.defaultSize(width: 1400, height: 880)
            .commands {
                CommandGroup(replacing: .newItem) {
                    Button(state.section == "pdf" ? "Open PDF…" : "Open Image…") { if state.section == "pdf" { state.pdfWorkspace.choose() } else { state.selected = "splitter"; model.open() } }.keyboardShortcut("o")
                    Button("Open Video for GIF…") { state.selected = "gif"; gif.choose() }.keyboardShortcut("o", modifiers: [.command, .shift])
                    Button("Export Slides…", action: model.export).keyboardShortcut("e", modifiers: [.command, .shift]).disabled(model.source == nil || model.busy)
                }
                CommandGroup(after: .pasteboard) { Button("Paste Image") { state.selected = "splitter"; model.paste() }.keyboardShortcut("v", modifiers: [.command, .shift]) }
            }
    }
}
#endif
