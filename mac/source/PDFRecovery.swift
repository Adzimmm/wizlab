import Foundation
import AppKit
import PDFKit

struct PDFRecoverySnapshot: Codable {
    let version: Int
    let pdf: Data
    let name: String
    let source: URL?
    let imported: [URL]
    let action: String
    let selection: [Int]
    let range: String
    let format: String
    let screen: Bool
    let organize: Bool
    let grouped: Bool
    let groups: String
    let groupNames: String
    let savedAt: Date
}

enum PDFRecoveryStore {
    static func read(_ url: URL) throws -> PDFRecoverySnapshot {
        let value = try JSONDecoder().decode(PDFRecoverySnapshot.self, from: Data(contentsOf: url))
        guard value.version == 1, value.pdf.isEmpty || (PDFDocument(data: value.pdf)?.pageCount ?? 0) > 0 else { throw CompressionEngine.failure("Invalid recovery document.") }
        return value
    }
    static func write(_ data: Data, to url: URL) throws {
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        if let next = try? JSONDecoder().decode(PDFRecoverySnapshot.self, from: data), next.pdf.isEmpty {
            try data.write(to: url.appendingPathExtension("previous"), options: .atomic)
        } else if let previous = try? read(url) {
            try JSONEncoder().encode(previous).write(to: url.appendingPathExtension("previous"), options: .atomic)
        }
        try data.write(to: url, options: .atomic)
        try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: url.path)
    }
}

extension PDFWorkspaceModel {
    nonisolated static var defaultRecoveryURL: URL? {
        #if TESTING
        return nil
        #else
        return FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first?.appendingPathComponent("WizLab/PDFWorkspace/session.json")
        #endif
    }
    func restoreRecovery() {
        guard let recoveryURL else { return }
        var recovered: PDFRecoverySnapshot?
        for candidate in [recoveryURL, recoveryURL.appendingPathExtension("previous")] {
            if let value = try? PDFRecoveryStore.read(candidate) { recovered = value; break }
        }
        guard let value = recovered else {
            if FileManager.default.fileExists(atPath: recoveryURL.path) { recoveryStatus = "Recovery unreadable · existing files kept" }
            return
        }
        document = value.pdf.isEmpty ? PDFDocument() : PDFDocument(data: value.pdf)!
        name = value.name; source = value.source; importedURLs = Set(value.imported)
        action = PDFAction(rawValue: value.action) ?? .merge
        selection = Set(value.selection.filter { (0..<count).contains($0) })
        range = value.range; format = value.format; screen = value.screen; organize = value.organize
        groupedSplit = value.grouped; groupRanges = value.groups; groupNames = value.groupNames
        revision = UUID()
        if count > 0 { status = "Recovered your last workspace · \(count) pages." }
        recoveryStatus = count > 0 ? "Workspace recovered" : "Autosave ready"
    }
    func scheduleRecovery() {
        guard recoveryReady, recoveryURL != nil else { return }
        recoveryDirty = true
        recoveryTask?.cancel()
        recoveryStatus = "Saving workspace…"
        let task = DispatchWorkItem { [weak self] in self?.flushRecovery() }
        recoveryTask = task
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5, execute: task)
    }
    func flushRecovery() {
        recoveryTask?.cancel(); recoveryTask = nil
        guard recoveryReady, recoveryDirty, let recoveryURL else { return }
        do {
            let snapshot = PDFRecoverySnapshot(version: 1, pdf: try count == 0 ? Data() : PDFToolsEngine.data(document), name: name, source: source, imported: Array(importedURLs), action: action.rawValue, selection: selection.sorted(), range: range, format: format, screen: screen, organize: organize, grouped: groupedSplit, groups: groupRanges, groupNames: groupNames, savedAt: Date())
            let data = try JSONEncoder().encode(snapshot)
            try PDFRecoveryStore.write(data, to: recoveryURL)
            recoveryDirty = false
            recoveryStatus = "Workspace saved locally"
        } catch { recoveryStatus = "Autosave failed · use Save As" }
    }
    static func splitGroups(_ text: String, count: Int) throws -> [[Int]] {
        let normalized = text.replacingOccurrences(of: "–", with: "-").replacingOccurrences(of: "—", with: "-")
        return try normalized.split(separator: ",", omittingEmptySubsequences: false).map { try parseRange(String($0), count: count).sorted() }
    }
    func exportGroups(policy: OutputPolicy, history: HistoryStore) {
        guard count > 0, !busy else { return }
        do {
            let groups = try Self.splitGroups(groupRanges, count: count)
            let names = groupNames.components(separatedBy: .newlines)
            let data = try PDFToolsEngine.data(document), base = name, input = source
            busy = true; error = nil; outputs = []; status = "Exporting \(groups.count) groups…"
            Task {
                let result: ([URL], String?) = await Task.detached {
                    var urls: [URL] = []
                    do {
                        guard let doc = PDFDocument(data: data) else { throw CompressionEngine.failure("Cannot read workspace.") }
                        for (index, pages) in groups.enumerated() {
                            let output = PDFDocument()
                            for i in pages { guard let page = doc.page(at: i)?.copy() as? PDFPage else { throw CompressionEngine.failure("Cannot read page \(i + 1).") }; output.insert(page, at: output.pageCount) }
                            let custom = index < names.count ? names[index].trimmingCharacters(in: .whitespacesAndNewlines).replacingOccurrences(of: "/", with: "-").replacingOccurrences(of: ":", with: "-") : ""
                            let stem = custom.isEmpty ? base + "_group_\(index + 1)" : custom
                            // Group exports always preserve earlier outputs, even for repeated names.
                            let safe = OutputPolicy(folder: policy.folder, suffix: policy.suffix, replace: false)
                            urls.append(try safe.save(PDFToolsEngine.data(output), stem: stem, ext: "pdf"))
                        }
                        return (urls, nil)
                    } catch { return (urls, error.localizedDescription) }
                }.value
                outputs = result.0; error = result.1; busy = false
                status = "\(outputs.count) grouped PDFs saved." + (error == nil ? "" : " Export stopped; completed files kept.")
                for url in outputs { history.add(tool: "Split PDF", input: input ?? url, output: url, result: "Exported group", before: data.count, after: PDFToolsEngine.fileSize(url)) }
            }
        } catch { self.error = error.localizedDescription }
    }
}
