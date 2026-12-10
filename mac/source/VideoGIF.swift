import SwiftUI
import AppKit
import AVKit
import UniformTypeIdentifiers

@MainActor final class VideoGIFModel: ObservableObject {
    @Published private(set) var info: GIFVideoInfo?
    @Published var settings = GIFSettings() { didSet { if oldValue != settings { invalidate() } } }
    @Published private(set) var artifact: GIFArtifact?
    @Published private(set) var savedURL: URL?
    @Published private(set) var busy = false
    @Published private(set) var loading = false
    @Published private(set) var progress = 0.0
    @Published var error: String?
    @Published private(set) var status = "Choose a video to get started."
    @Published var showGIF = false
    let player = AVPlayer()
    private var operation: Task<Void, Never>?
    private var loadTask: Task<Void, Never>?
    private let temporary = FileManager.default.temporaryDirectory.appendingPathComponent("WizLab-GIF-" + UUID().uuidString)

    func choose() {
        guard !busy else { return }
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.movie, .mpeg4Movie, .quickTimeMovie]
        panel.allowsMultipleSelection = false
        if panel.runModal() == .OK, let url = panel.url { load(url) }
    }
    func load(_ url: URL, restoring: [String: String]? = nil) {
        guard !busy else { return }
        loadTask?.cancel(); player.pause(); player.replaceCurrentItem(with: nil)
        // A temporary MP4 made from the previous MKV/WebM is no longer needed.
        if let previous = info, previous.original != nil { try? FileManager.default.removeItem(at: previous.url) }
        invalidate(); info = nil; error = nil; loading = true; status = "Reading your video…"
        loadTask = Task {
            do {
                var video: GIFVideoInfo
                do {
                    video = try await GIFEngine.inspect(url)
                    if await !GIFEngine.canDecode(video) { throw GIFEngine.failure("macOS cannot decode this video's pictures.") }
                } catch {
                    // MKV, WebM, AVI…: macOS cannot play them, so a temporary MP4 is made first.
                    try Task.checkCancellation()
                    status = "Preparing this \(url.pathExtension.uppercased()) video… Large videos take a moment."
                    let prepared = try await GIFEngine.prepare(url, into: temporary)
                    try Task.checkCancellation()
                    video = try await GIFEngine.inspect(prepared)
                    video.original = url
                }
                try Task.checkCancellation()
                info = video
                var next = GIFSettings(); next.end = min(5, video.duration)
                if let restoring {
                    next.start = max(0, min(Double(restoring["start"] ?? "") ?? 0, video.duration - 0.1))
                    next.end = min(video.duration, min(next.start + 30, max(next.start + 0.1, Double(restoring["end"] ?? "") ?? next.start + 5)))
                    next.maxEdge = min(960, max(160, Int(restoring["edge"] ?? "") ?? 480))
                    next.fps = min(24, max(5, Int(restoring["fps"] ?? "") ?? 15))
                    next.loop = restoring["loop"] != "false"
                }
                settings = next
                player.replaceCurrentItem(with: AVPlayerItem(url: video.url)); player.isMuted = true
                seekToStart(); loading = false; status = "Set your clip, then generate a preview."
            } catch {
                guard !Task.isCancelled else { return }
                loading = false
                self.error = "Couldn't open this video. Try an MP4 or MOV that plays in QuickTime.\n" + error.localizedDescription
                status = "Choose another video to continue."
            }
        }
    }
    func setStart(_ value: Double) {
        guard let info, value.isFinite else { return }
        var next = settings
        next.start = max(0, min(value, info.duration - 0.1))
        next.end = min(info.duration, min(next.start + 30, max(next.start + 0.1, next.end)))
        settings = next; seekToStart()
    }
    func setEnd(_ value: Double) {
        guard let info, value.isFinite else { return }
        settings.end = min(info.duration, min(settings.start + 30, max(settings.start + 0.1, value)))
    }
    func preset(_ name: String) {
        var next = settings
        switch name {
        case "Small": next.maxEdge = 320; next.fps = 10
        case "Smooth": next.maxEdge = 720; next.fps = 24
        default: next.maxEdge = 480; next.fps = 15
        }
        settings = next
    }
    var presetName: String {
        if settings.maxEdge == 320 && settings.fps == 10 { return "Small" }
        if settings.maxEdge == 480 && settings.fps == 15 { return "Balanced" }
        if settings.maxEdge == 720 && settings.fps == 24 { return "Smooth" }
        return "Custom"
    }
    func seekToStart() { player.pause(); player.seek(to: CMTime(seconds: settings.start, preferredTimescale: 600), toleranceBefore: .zero, toleranceAfter: .zero) }
    func playClip() {
        player.currentItem?.forwardPlaybackEndTime = CMTime(seconds: settings.end, preferredTimescale: 600)
        player.seek(to: CMTime(seconds: settings.start, preferredTimescale: 600))
        player.play()
    }
    private func invalidate() {
        if let artifact { try? FileManager.default.removeItem(at: artifact.url) }
        artifact = nil; savedURL = nil; showGIF = false; error = nil
        status = "Settings changed. Generate a preview when you're ready."
    }
    func generate() {
        guard let info, !busy, !loading else { return }
        invalidate(); busy = true; progress = 0; status = "Creating your GIF…"; player.pause()
        let spec = settings, directory = temporary
        operation = Task {
            do {
                let result = try await GIFEngine.render(info, settings: spec, directory: directory) { [self] value in
                    await MainActor.run { self.progress = value }
                }
                artifact = result; showGIF = true; status = "Preview ready. Save it when you're happy."
            } catch {
                if Task.isCancelled { status = "Cancelled. Your video is ready to try again." }
                else { self.error = error.localizedDescription; status = "Couldn't create the GIF." }
            }
            busy = false; operation = nil
        }
    }
    func cancel() { operation?.cancel(); status = "Cancelling…" }
    func save(policy: OutputPolicy, history: HistoryStore) {
        guard let artifact, let info, !busy else { return }
        busy = true; status = "Saving your GIF…"
        operation = Task {
            do {
                let output = try await Task.detached(priority: .userInitiated) {
                    let data = try Data(contentsOf: artifact.url, options: .mappedIfSafe)
                    return try policy.save(data, stem: info.source.deletingPathExtension().lastPathComponent, ext: "gif")
                }.value
                savedURL = output; status = "Saved. Your GIF is ready to share."
                let s = artifact.settings
                history.add(tool: "Video to GIF", input: info.source, output: output, result: "Saved GIF", before: (try? info.source.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0, after: artifact.bytes,
                            settings: ["start": String(s.start), "end": String(s.end), "edge": String(s.maxEdge), "fps": String(s.fps), "loop": String(s.loop)])
            } catch { self.error = error.localizedDescription; status = "Couldn't save. Choose another output folder." }
            busy = false; operation = nil
        }
    }
    deinit {
        operation?.cancel(); loadTask?.cancel()
        try? FileManager.default.removeItem(at: temporary)
    }
}

/// The video with the standard Mac controls. AppKit's AVPlayerView is used instead of SwiftUI's VideoPlayer,
/// which crashes on macOS 27 when it first appears (AVKit SwiftUI type metadata fails to load).
private struct VideoPreview: NSViewRepresentable {
    let player: AVPlayer
    func makeNSView(context: Context) -> AVPlayerView {
        let view = AVPlayerView()
        view.controlsStyle = .inline
        view.videoGravity = .resizeAspect
        view.showsFullScreenToggleButton = false
        view.player = player
        return view
    }
    func updateNSView(_ view: AVPlayerView, context: Context) { if view.player !== player { view.player = player } }
    static func dismantleNSView(_ view: AVPlayerView, coordinator: ()) { view.player?.pause() }
}

private struct GIFAnimationView: NSViewRepresentable {
    let url: URL
    let animate: Bool
    func makeNSView(context: Context) -> NSImageView {
        let view = NSImageView()
        view.imageScaling = .scaleProportionallyUpOrDown
        view.image = NSImage(contentsOf: url)
        view.animates = animate
        view.setContentHuggingPriority(.defaultLow, for: .horizontal)
        view.setContentHuggingPriority(.defaultLow, for: .vertical)
        return view
    }
    func updateNSView(_ view: NSImageView, context: Context) { view.animates = animate }
}

struct VideoGIFView: View {
    @EnvironmentObject var gif: VideoGIFModel
    @EnvironmentObject var preferences: AppPreferences
    @EnvironmentObject var history: HistoryStore
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var animate = true
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                StudioHeading(title: "Video to GIF", subtitle: "Turn a moment into a loop. Trim, preview, then save.", icon: "film.stack")
                WorkflowSteps(current: gif.info == nil ? 0 : gif.artifact == nil ? 1 : 2, labels: ["Choose video", "Trim & customise", "Preview & save"])
                if gif.info == nil { emptyState }
                else {
                    HStack(alignment: .top, spacing: 20) {
                        preview.frame(maxWidth: .infinity)
                        inspector.frame(width: 286)
                    }
                }
                if let error = gif.error {
                    Label(error, systemImage: "exclamationmark.circle").font(.callout).foregroundStyle(.red)
                        .textSelection(.enabled).padding(16).frame(maxWidth: .infinity, alignment: .leading).studioCard()
                }
                Label("Processed on your Mac · GIFs have no audio", systemImage: "lock.shield")
                    .font(.caption).foregroundStyle(.secondary)
            }.padding(30).frame(maxWidth: 1200).frame(maxWidth: .infinity)
        }.background(StudioBackground())
            .safeAreaInset(edge: .bottom, spacing: 0) {
                if gif.info != nil { actionBar }
            }
            .onDisappear { gif.player.pause() }
            .onChange(of: gif.showGIF) { _, value in if value { gif.player.pause() } }
            .onAppear { animate = !reduceMotion }
            .onChange(of: reduceMotion) { _, value in animate = !value }
    }
    private var emptyState: some View {
        VStack(spacing: 24) {
            StudioDropArea(title: "Drop a video to make your first GIF", detail: "MP4, MOV, M4V, MKV, WebM, AVI and other videos.", symbol: "film.stack", buttonTitle: "Choose video", choose: gif.choose) { urls in if let first = urls.first { gif.load(first) } }
                .disabled(gif.loading)
            if gif.loading { ProgressView(gif.status).padding() }
            HStack(spacing: 18) {
                feature("scissors", "Keep the best part", "Choose any clip up to 30 seconds.")
                feature("slider.horizontal.3", "Find the right size", "Balance detail, smoothness and file size.")
                feature("play.rectangle", "See it before saving", "Preview the GIF and its exact size.")
            }
        }
    }
    private func feature(_ symbol: String, _ title: String, _ detail: String) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Image(systemName: symbol).foregroundStyle(preferences.accent).font(.title3)
            Text(title).font(.subheadline.weight(.semibold))
            Text(detail).font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }.frame(maxWidth: .infinity, alignment: .leading).padding(22).studioCard()
    }
    private var preview: some View {
        VStack(alignment: .leading, spacing: 18) {
            HStack {
                VStack(alignment: .leading, spacing: 4) {
                    Text(gif.info?.source.lastPathComponent ?? "").font(.headline).lineLimit(1).truncationMode(.middle)
                    Text("\(gif.info?.width ?? 0) × \(gif.info?.height ?? 0) · \(String(format: "%.1f", gif.info?.duration ?? 0))s")
                        .font(.caption.monospacedDigit()).foregroundStyle(.secondary)
                }
                Spacer()
                Button("Change", action: gif.choose).disabled(gif.busy).fastHelp("Choose another video")
            }
            Picker("Preview", selection: $gif.showGIF) {
                Text("Original video").tag(false)
                Text("GIF preview").tag(true).disabled(gif.artifact == nil)
            }.pickerStyle(.segmented)
            ZStack {
                RoundedRectangle(cornerRadius: 12).fill(Color.black.opacity(0.9))
                if gif.showGIF, let result = gif.artifact {
                    GIFAnimationView(url: result.url, animate: animate).id(result.url)
                        .padding(12).accessibilityLabel("Animated GIF preview")
                } else { VideoPreview(player: gif.player).clipShape(RoundedRectangle(cornerRadius: 12)) }
            }.frame(height: 300)
            HStack {
                if gif.showGIF, let result = gif.artifact {
                    Label(ByteCountFormatter.string(fromByteCount: Int64(result.bytes), countStyle: .file), systemImage: "doc")
                    Text("\(result.width) × \(result.height) · \(result.frames) frames").foregroundStyle(.secondary)
                    Spacer()
                    Button(animate ? "Pause" : "Play") { animate.toggle() }
                } else {
                    Text("Clip: \(String(format: "%.1f", gif.settings.start))s – \(String(format: "%.1f", gif.settings.end))s")
                        .foregroundStyle(.secondary)
                    Spacer()
                    Button { gif.playClip() } label: { Label("Play selection", systemImage: "play.fill") }
                        .disabled(gif.busy)
                }
            }.font(.caption.monospacedDigit()).buttonStyle(.borderless)
        }.padding(22).studioCard()
    }
    private var actionBar: some View {
        HStack(spacing: 20) {
            HStack(spacing: 10) {
                Image(systemName: gif.savedURL != nil ? "checkmark.circle.fill" : gif.artifact != nil ? "checkmark.circle" : "info.circle")
                    .foregroundStyle(gif.savedURL != nil ? Color.green : preferences.accent)
                VStack(alignment: .leading, spacing: 7) {
                    Text(gif.status).font(.callout).fixedSize(horizontal: false, vertical: true)
                    if gif.busy && gif.artifact == nil { ProgressView(value: gif.progress).frame(maxWidth: 280) }
                }
            }
            Spacer(minLength: 0)
            if gif.busy && gif.artifact == nil { Button("Cancel", action: gif.cancel) }
            if let saved = gif.savedURL {
                Button { NSWorkspace.shared.activateFileViewerSelecting([saved]) } label: { Label("Show GIF in Finder", systemImage: "folder") }.buttonStyle(StudioPrimaryButton())
            } else if gif.artifact != nil {
                Button { gif.save(policy: preferences.policy, history: history) } label: { Label("Save GIF", systemImage: "square.and.arrow.down") }
                    .buttonStyle(StudioPrimaryButton()).disabled(gif.busy).keyboardShortcut("s", modifiers: .command)
            } else {
                Button(action: gif.generate) { Label(gif.busy ? "Creating GIF…" : "Generate GIF preview", systemImage: "sparkles") }
                    .buttonStyle(StudioPrimaryButton()).disabled(gif.busy).keyboardShortcut(.return, modifiers: .command)
            }
        }.padding(.horizontal, 30).padding(.vertical, 16)
            .background(.regularMaterial).overlay(alignment: .top) { Divider() }
    }
    private var inspector: some View {
        VStack(alignment: .leading, spacing: 22) {
            VStack(alignment: .leading, spacing: 16) {
                Label("Clip settings", systemImage: "slider.horizontal.3").font(.headline)
                HStack {
                    Text("Trim").font(.subheadline.weight(.semibold)); Spacer()
                    Text(String(format: "%.1f seconds", gif.settings.duration)).font(.caption.monospacedDigit()).foregroundStyle(preferences.accent)
                }
                timeField("Start", binding: Binding(get: { gif.settings.start }, set: { gif.setStart($0) }))
                Slider(value: Binding(get: { gif.settings.start }, set: { gif.setStart($0) }), in: 0...max(0.001, (gif.info?.duration ?? 1) - 0.1))
                    .accessibilityLabel("Clip start").disabled((gif.info?.duration ?? 0) <= 0.11)
                timeField("End", binding: Binding(get: { gif.settings.end }, set: { gif.setEnd($0) }))
                Slider(value: Binding(get: { gif.settings.end }, set: { gif.setEnd($0) }), in: (gif.settings.start + 0.1)...max(gif.settings.start + 0.101, min(gif.info?.duration ?? 1, gif.settings.start + 30)))
                    .accessibilityLabel("Clip end").disabled((gif.info?.duration ?? 0) <= 0.11)
                Text("Up to 30 seconds per GIF. Shorter clips make smaller files.").font(.caption).foregroundStyle(.secondary)
                Divider()
                Text("Quality preset").font(.subheadline.weight(.semibold))
                Picker("Quality preset", selection: Binding(get: { gif.presetName }, set: { gif.preset($0) })) {
                    Text("Small").tag("Small"); Text("Balanced").tag("Balanced"); Text("Smooth").tag("Smooth")
                    if gif.presetName == "Custom" { Text("Custom").tag("Custom") }
                }.labelsHidden().pickerStyle(.segmented)
                Picker("Longest edge", selection: $gif.settings.maxEdge) {
                    ForEach([320, 480, 640, 720, 960], id: \.self) { Text("\($0) px").tag($0) }
                }
                Picker("Frame rate", selection: $gif.settings.fps) {
                    ForEach([5, 10, 15, 20, 24], id: \.self) { Text("\($0) FPS").tag($0) }
                }
                Text("Aspect ratio is preserved. Small videos keep their original resolution.").font(.caption).foregroundStyle(.secondary)
                Toggle("Loop forever", isOn: $gif.settings.loop).toggleStyle(.switch).controlSize(.small)
            }.disabled(gif.busy || gif.loading)
            Divider()
            VStack(alignment: .leading, spacing: 10) {
                Label("Save to", systemImage: "folder").font(.subheadline.weight(.semibold))
                Text(preferences.outputFolder.path).font(.caption).foregroundStyle(.secondary).lineLimit(2).truncationMode(.middle)
                Button("Change folder…", action: preferences.chooseFolder).disabled(gif.busy)
            }
        }.padding(22).studioCard()
    }
    private func timeField(_ title: String, binding: Binding<Double>) -> some View {
        HStack {
            Text(title).font(.caption).foregroundStyle(.secondary)
            Spacer()
            TextField(title, value: binding, format: .number.precision(.fractionLength(1)))
                .textFieldStyle(.roundedBorder).multilineTextAlignment(.trailing).frame(width: 70)
            Text("sec").font(.caption).foregroundStyle(.secondary)
        }
    }
}
