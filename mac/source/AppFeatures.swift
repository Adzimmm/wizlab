import SwiftUI
import AppKit

struct OutputPolicy: Sendable {
    let folder: URL
    let suffix: String
    let replace: Bool

    func save(_ data: Data, stem: String, ext: String) throws -> URL {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let cleanedSuffix = suffix.replacingOccurrences(of: "/", with: "-").replacingOccurrences(of: ":", with: "-")
        let safeSuffix = cleanedSuffix.isEmpty ? "_WiseLab" : cleanedSuffix
        let base = stem + safeSuffix
        var number = 1
        while true {
            let name = base + (number == 1 ? "" : "_\(number)")
            let target = folder.appendingPathComponent(name).appendingPathExtension(ext)
            if replace {
                try data.write(to: target, options: .atomic)
                return target
            }
            do {
                try data.write(to: target, options: .withoutOverwriting)
                return target
            } catch let error as NSError where error.domain == NSCocoaErrorDomain && error.code == NSFileWriteFileExistsError {
                number += 1
            }
        }
    }
}

@MainActor final class AppPreferences: ObservableObject {
    @Published var appearance: String { didSet { UserDefaults.standard.set(appearance, forKey: "appearance") } }
    @Published var accentHex: String { didSet { UserDefaults.standard.set(accentHex, forKey: "accentHex") } }
    @Published var outputFolder: URL { didSet { UserDefaults.standard.set(outputFolder.path, forKey: "outputFolder") } }
    @Published var outputSuffix: String { didSet { UserDefaults.standard.set(outputSuffix, forKey: "outputSuffix") } }
    @Published var replaceExisting: Bool { didSet { UserDefaults.standard.set(replaceExisting, forKey: "replaceExisting") } }
    @Published var defaultImageFormat: String { didSet { UserDefaults.standard.set(defaultImageFormat, forKey: "defaultImageFormat") } }
    @Published var imageQuality: Double { didSet { UserDefaults.standard.set(imageQuality, forKey: "imageQuality") } }
    @Published var pdfScreen: Bool { didSet { UserDefaults.standard.set(pdfScreen, forKey: "pdfScreen") } }
    @Published var favoriteTools: [String] { didSet { UserDefaults.standard.set(favoriteTools, forKey: "favoriteTools") } }

    init() {
        let defaults = UserDefaults.standard
        appearance = defaults.string(forKey: "appearance") ?? "System"
        let savedAccent = defaults.string(forKey: "accentHex") ?? "#0057B8"
        accentHex = StudioPalette.presets.contains(where: { $0.light == savedAccent }) ? savedAccent : "#0057B8"
        favoriteTools = defaults.stringArray(forKey: "favoriteTools") ?? []
        outputFolder = defaults.string(forKey: "outputFolder").map { URL(fileURLWithPath: $0) } ?? FileManager.default.urls(for: .downloadsDirectory, in: .userDomainMask).first!
        outputSuffix = defaults.string(forKey: "outputSuffix") ?? "_WiseLab"
        replaceExisting = defaults.bool(forKey: "replaceExisting")
        defaultImageFormat = defaults.string(forKey: "defaultImageFormat") ?? "PNG"
        imageQuality = defaults.object(forKey: "imageQuality") as? Double ?? 0.8
        pdfScreen = defaults.object(forKey: "pdfScreen") as? Bool ?? true
    }
    var accent: Color { StudioPalette.color(hex: accentHex, appearance: appearance) }
    func toggleFavorite(_ id: String) {
        if favoriteTools.contains(id) { favoriteTools.removeAll { $0 == id } }
        else { favoriteTools.append(id) }
    }
    var policy: OutputPolicy { OutputPolicy(folder: outputFolder, suffix: outputSuffix, replace: replaceExisting) }
    func chooseFolder() {
        let panel = NSOpenPanel()
        panel.canChooseFiles = false; panel.canChooseDirectories = true; panel.canCreateDirectories = true
        panel.directoryURL = outputFolder
        if panel.runModal() == .OK, let url = panel.url { outputFolder = url }
    }
}

extension Color {
    init(hex: String) {
        let value = Int(hex.trimmingCharacters(in: CharacterSet(charactersIn: "#")), radix: 16) ?? 0x6688A8
        self.init(red: Double((value >> 16) & 255) / 255, green: Double((value >> 8) & 255) / 255, blue: Double(value & 255) / 255)
    }
    var hexString: String {
        let color = NSColor(self).usingColorSpace(.deviceRGB) ?? .systemBlue
        return String(format: "#%02X%02X%02X", Int(color.redComponent * 255), Int(color.greenComponent * 255), Int(color.blueComponent * 255))
    }
}

struct HistoryEntry: Codable, Identifiable {
    var id = UUID()
    let date: Date
    let tool: String
    let input: String
    let output: String?
    let result: String
    let before: Int
    let after: Int
    var inputs: [String]?
    var settings: [String: String]?
}

@MainActor final class HistoryStore: ObservableObject {
    @Published private(set) var entries: [HistoryEntry] = []
    private let fileOverride: URL?
    private var file: URL {
        if let fileOverride { return fileOverride }
        let support = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first!
        return support.appendingPathComponent("WiseLab/history.json")
    }
    init(fileURL: URL? = nil) {
        fileOverride = fileURL
        if let data = try? Data(contentsOf: file), let decoded = try? JSONDecoder().decode([HistoryEntry].self, from: data) { entries = decoded }
    }
    func add(tool: String, input: URL, output: URL?, result: String, before: Int = 0, after: Int = 0, inputs: [URL]? = nil, settings: [String: String]? = nil) {
        entries.insert(HistoryEntry(date: Date(), tool: tool, input: input.path, output: output?.path, result: result, before: before, after: after, inputs: inputs?.map(\.path), settings: settings), at: 0)
        entries = Array(entries.prefix(500))
        persist()
    }
    func remove(_ id: UUID) { entries.removeAll { $0.id == id }; persist() }
    func clear() { entries = []; persist() }
    private func persist() {
        do {
            try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
            try JSONEncoder().encode(entries).write(to: file, options: .atomic)
        } catch { NSLog("WizLab history could not be saved: %@", error.localizedDescription) }
    }
}

struct StatusBadge: View {
    let text: String
    var busy = false
    var done = false
    var body: some View {
        Label(text, systemImage: busy ? "arrow.triangle.2.circlepath" : done ? "checkmark.circle.fill" : "circle.fill")
            .font(.caption.weight(.medium))
            .foregroundStyle(busy ? Color.orange : done ? Color.green : Color.secondary)
            .padding(.horizontal, 10).padding(.vertical, 6)
            .background((busy ? Color.orange : done ? Color.green : Color.secondary).opacity(0.09), in: Capsule())
    }
}

enum CSVReport {
    static func field(_ string: String) -> String { "\"" + string.replacingOccurrences(of: "\"", with: "\"\"") + "\"" }
    @MainActor static func export(name: String, rows: [[String]]) {
        let panel = NSSavePanel()
        panel.nameFieldStringValue = name + ".csv"
        panel.allowedContentTypes = [.commaSeparatedText]
        guard panel.runModal() == .OK, let url = panel.url else { return }
        let text = rows.map { $0.map(field).joined(separator: ",") }.joined(separator: "\n") + "\n"
        do { try text.write(to: url, atomically: true, encoding: .utf8) }
        catch { NSAlert(error: error).runModal() }
    }
}
