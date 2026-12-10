import SwiftUI
import AppKit
import ImageIO

@main struct WizLabUIReview {
    @MainActor static func main() async throws {
        let root = URL(fileURLWithPath: "/Users/adzim/Documents/Codex/2026-10-21/de/work")
        let review = root.appendingPathComponent("ui-review")
        try FileManager.default.createDirectory(at: review, withIntermediateDirectories: true)
        _ = NSApplication.shared
        NSImage(contentsOf: root.appendingPathComponent("WizLab.app/Contents/Resources/StudioIcon.png"))?.setName("StudioIcon")
        let preferences = AppPreferences()
        preferences.outputFolder = review.appendingPathComponent("exports")
        preferences.outputSuffix = "_WizLab"; preferences.replaceExisting = false
        let history = HistoryStore(fileURL: review.appendingPathComponent("history.json"))
        let state = UtilityState(), gif = VideoGIFModel()
        let splitter = Model(), download = DownloadModel(), raw = RawModel(), enhance = EnhanceModel(), compressors = CompressorStore()
        func content(_ scheme: ColorScheme, width: CGFloat = 1280, height: CGFloat = 850) -> some View {
            UtilityView().environmentObject(state).environmentObject(preferences).environmentObject(history)
                .environmentObject(gif).environmentObject(splitter).environmentObject(download).environmentObject(raw)
                .environmentObject(enhance).environmentObject(compressors)
                .environment(\.colorScheme, scheme).frame(width: width, height: height)
        }
        func snapshot(_ name: String, mode: String, width: CGFloat = 1280, height: CGFloat = 850) async throws {
            preferences.appearance = mode
            let hosting = NSHostingView(rootView: content(mode == "Dark" ? .dark : .light, width: width, height: height))
            let rect = NSRect(x: 0, y: 0, width: width, height: height)
            let window = NSWindow(contentRect: rect, styleMask: .borderless, backing: .buffered, defer: false)
            window.isReleasedWhenClosed = false; window.contentView = hosting
            window.appearance = NSAppearance(named: mode == "Dark" ? .darkAqua : .aqua)
            hosting.frame = rect; hosting.layoutSubtreeIfNeeded()
            try await Task.sleep(for: .milliseconds(150))
            hosting.layoutSubtreeIfNeeded()
            guard let rep = hosting.bitmapImageRepForCachingDisplay(in: hosting.bounds) else { fatalError("UI render failed") }
            hosting.cacheDisplay(in: hosting.bounds, to: rep)
            guard let png = rep.representation(using: .png, properties: [:]) else { fatalError("UI render failed") }
            try png.write(to: review.appendingPathComponent("\(name)-\(mode).png"))
            window.contentView = nil
        }
        for mode in ["Light", "Dark"] {
            preferences.appearance = mode
            for page in ["home", "image", "gif", "settings"] {
                state.selected = page
                let hosting = NSHostingView(rootView: content(mode == "Dark" ? .dark : .light))
                let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1280, height: 850), styleMask: .borderless, backing: .buffered, defer: false)
                window.isReleasedWhenClosed = false
                window.contentView = hosting
                window.appearance = NSAppearance(named: mode == "Dark" ? .darkAqua : .aqua)
                hosting.frame = NSRect(x: 0, y: 0, width: 1280, height: 850)
                hosting.layoutSubtreeIfNeeded()
                try await Task.sleep(for: .milliseconds(150))
                hosting.layoutSubtreeIfNeeded()
                guard let rep = hosting.bitmapImageRepForCachingDisplay(in: hosting.bounds) else { fatalError("UI render failed") }
                hosting.cacheDisplay(in: hosting.bounds, to: rep)
                guard let png = rep.representation(using: .png, properties: [:]) else { fatalError("UI render failed") }
                try png.write(to: review.appendingPathComponent("\(page)-\(mode).png"))
                window.contentView = nil
            }
        }
        print("PASS: eight Light/Dark native UI renders")
        func waitFor(_ predicate: @MainActor () -> Bool) async throws {
            for _ in 0..<6000 {
                if predicate() { return }
                try await Task.sleep(for: .milliseconds(10))
            }
            fatalError("Timed out waiting for GIF model")
        }
        let input = root.appendingPathComponent("gif-tests/WizLab sample.mp4")
        gif.load(input)
        try await waitFor { !gif.loading }
        precondition(gif.info != nil && gif.error == nil)
        gif.setStart(0.5); gif.setEnd(2)
        gif.preset("Small")
        gif.generate()
        try await waitFor { !gif.busy }
        precondition(gif.artifact != nil && gif.error == nil)
        state.selected = "history"; state.selected = "gif"
        precondition(gif.artifact != nil, "Navigation lost the preview")
        try await snapshot("gif-loaded", mode: "Light")
        try await snapshot("gif-loaded-minimum", mode: "Dark", width: 1100, height: 720)
        gif.save(policy: preferences.policy, history: history)
        try await waitFor { !gif.busy }
        let saved = gif.savedURL!
        precondition(FileManager.default.fileExists(atPath: saved.path))
        let source = CGImageSourceCreateWithURL(saved as CFURL, nil)!
        precondition(CGImageSourceGetCount(source) == 15, "Saved GIF lost frames")
        precondition(history.entries.first?.tool == "Video to GIF")
        let savedSettings = history.entries.first!.settings!
        let bytes = try Data(contentsOf: saved)
        gif.setEnd(2.5)
        precondition(gif.artifact == nil && gif.savedURL == nil, "Stale preview could be saved")
        gif.load(input, restoring: savedSettings)
        try await waitFor { !gif.loading }
        precondition(abs(gif.settings.start - 0.5) < 0.01 && abs(gif.settings.end - 2) < 0.01 && gif.settings.fps == 10)
        gif.generate()
        try await waitFor { !gif.busy }
        gif.save(policy: preferences.policy, history: history)
        try await waitFor { !gif.busy }
        precondition(gif.savedURL != saved, "Existing output replaced")
        let preserved = try Data(contentsOf: saved)
        precondition(preserved == bytes, "First output modified")
        gif.load(input); try await waitFor { !gif.loading }
        gif.generate(); gif.cancel()
        try await waitFor { !gif.busy }
        precondition(gif.artifact == nil, "Cancelled job published a partial GIF")
        print("PASS: GIF model import, trim/preset, preview, navigation persistence, save, history replay, stale preview invalidation, collision safety and cancellation")
    }
}
