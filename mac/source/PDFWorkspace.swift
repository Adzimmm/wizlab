import SwiftUI
import AppKit
import PDFKit
import UniformTypeIdentifiers

@MainActor final class PDFWorkspaceModel: ObservableObject {
    @Published var document = PDFDocument()
    @Published var revision = UUID()
    @Published var selection: Set<Int> = [] { didSet { scheduleRecovery() } }
    @Published var action: PDFAction = .merge { didSet { scheduleRecovery() } }
    @Published var organize = false { didSet { scheduleRecovery() } }
    @Published var busy = false
    @Published var hasUnsavedChanges = false
    @Published var error: String?
    @Published var status = "Drop a PDF to begin."
    @Published var name = "Untitled PDF"
    @Published var source: URL?
    var importedURLs: Set<URL> = []
    var previewDocument: PDFDocument?
    @Published var range = "" { didSet { scheduleRecovery() } }
    @Published var format = "PNG" { didSet { scheduleRecovery() } }
    @Published var screen = true { didSet { if oldValue != screen { compressed = nil; previewDocument = nil; showCompressed = false; revision = UUID() }; scheduleRecovery() } }
    /// Compression settings (Compress panel): JPEG quality, image resolution and longest image side.
    /// Preset 0 Smallest, 1 Balanced, 2 High quality, 3 Custom.
    @Published var compressPreset = UserDefaults.standard.object(forKey: "pdfCompressPreset") as? Int ?? 1 { didSet { compressionChanged() } }
    @Published var compressQuality = UserDefaults.standard.object(forKey: "pdfCompressQuality") as? Double ?? 0.65 { didSet { compressionChanged() } }
    @Published var compressResolution = UserDefaults.standard.object(forKey: "pdfCompressResolution") as? Double ?? 144 { didSet { compressionChanged() } }
    @Published var compressMaxSide = UserDefaults.standard.object(forKey: "pdfCompressMaxSide") as? Int ?? 2400 { didSet { compressionChanged() } }
    static let compressPresets: [(quality: Double, resolution: Double, maxSide: Int)] = [(0.5, 96, 1800), (0.65, 144, 2400), (0.85, 300, 6000)]
    func applyCompressPreset(_ preset: Int) {
        compressPreset = preset
        guard preset < Self.compressPresets.count else { return }
        let p = Self.compressPresets[preset]
        compressQuality = p.quality; compressResolution = p.resolution; compressMaxSide = p.maxSide
    }
    private func compressionChanged() {
        let d = UserDefaults.standard
        d.set(compressPreset, forKey: "pdfCompressPreset"); d.set(compressQuality, forKey: "pdfCompressQuality")
        d.set(compressResolution, forKey: "pdfCompressResolution"); d.set(compressMaxSide, forKey: "pdfCompressMaxSide")
        compressed = nil; previewDocument = nil; showCompressed = false
    }
    @Published var compressionOriginalBytes = 0
    @Published var compressed: Data?
    @Published var showCompressed = false
    @Published var outputs: [URL] = []
    @Published var undoStack: [Data] = []
    @Published var redoStack: [Data] = []
    @Published var groupedSplit = false { didSet { scheduleRecovery() } }
    @Published var groupRanges = "" { didSet { scheduleRecovery() } }
    @Published var groupNames = "" { didSet { scheduleRecovery() } }
    @Published var recoveryStatus = "Autosave ready"
    let recoveryURL: URL?
    var recoveryReady = false
    var recoveryDirty = false
    var recoveryTask: DispatchWorkItem?
    private var terminationToken: NSObjectProtocol?
    init(recoveryURL: URL? = PDFWorkspaceModel.defaultRecoveryURL) {
        self.recoveryURL = recoveryURL
        restoreRecovery(); hasUnsavedChanges = count > 0; recoveryReady = true
        terminationToken = NotificationCenter.default.addObserver(forName: NSApplication.willTerminateNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.flushRecovery() }
        }
    }
    deinit { recoveryTask?.cancel(); if let terminationToken { NotificationCenter.default.removeObserver(terminationToken) } }
    var count: Int { document.pageCount }
    var indices: [Int] { selection.isEmpty ? Array(0..<count) : selection.sorted() }
    var displayed: PDFDocument { if showCompressed, let doc = previewDocument { return doc }; return document }
    func changed() { hasUnsavedChanges = true; revision = UUID(); compressed = nil; previewDocument = nil; showCompressed = false; outputs = []; scheduleRecovery() }
    func checkpoint() throws {
        undoStack.append(try count == 0 ? Data() : PDFToolsEngine.data(document))
        if undoStack.count > 20 { undoStack.removeFirst() }
        redoStack = []
    }
    func undo() { restore(fromUndo: true) }
    func redo() { restore(fromUndo: false) }
    private func restore(fromUndo: Bool) {
        guard let current = count == 0 ? Data() : document.dataRepresentation(), let data = fromUndo ? undoStack.last : redoStack.last, let doc = data.isEmpty ? PDFDocument() : PDFDocument(data: data) else { return }
        if fromUndo { undoStack.removeLast(); redoStack.append(current) } else { redoStack.removeLast(); undoStack.append(current) }
        document = doc; selection = []; changed(); status = fromUndo ? "Change undone." : "Change restored."
    }
    func choose(images: Bool = false) {
        let panel = NSOpenPanel(); panel.allowedContentTypes = images ? [.image] : [.pdf]; panel.allowsMultipleSelection = true
        if panel.runModal() == .OK { add(panel.urls) }
    }
    func add(_ urls: [URL]) {
        guard !busy else { return }
        let isOpeningOriginal = count == 0 && urls.count == 1 && urls.first?.pathExtension.lowercased() == "pdf"
        do {
            var pages: [PDFPage] = []
            for url in urls {
                guard url.isFileURL else { throw CompressionEngine.failure("Choose files saved on your Mac.") }
                if url.pathExtension.lowercased() == "pdf" {
                    guard let doc = PDFDocument(url: url) else { throw CompressionEngine.failure("Cannot open \(url.lastPathComponent).") }
                    if doc.isLocked {
                        let alert = NSAlert(); alert.messageText = "Unlock \(url.lastPathComponent)"; alert.informativeText = "Enter the PDF password to open this document."
                        let password = NSSecureTextField(frame: NSRect(x: 0, y: 0, width: 260, height: 24)); alert.accessoryView = password
                        alert.addButton(withTitle: "Unlock"); alert.addButton(withTitle: "Cancel")
                        guard alert.runModal() == .alertFirstButtonReturn, doc.unlock(withPassword: password.stringValue) else { throw CompressionEngine.failure("PDF was not unlocked. Nothing was imported.") }
                    }
                    guard !doc.isEncrypted || doc.allowsDocumentAssembly else { throw CompressionEngine.failure("This PDF does not allow page assembly.") }
                    for i in 0..<doc.pageCount { if let p = doc.page(at: i)?.copy() as? PDFPage { pages.append(p) } }
                } else {
                    guard let image = NSImage(contentsOf: url), let page = PDFPage(image: image) else { throw CompressionEngine.failure("Cannot read \(url.lastPathComponent). Choose a PDF or supported image.") }
                    pages.append(page)
                }
            }
            guard !pages.isEmpty else { throw CompressionEngine.failure("No readable pages found.") }
            try checkpoint()
            if count == 0 { source = urls.first; name = urls.first?.deletingPathExtension().lastPathComponent ?? "Untitled PDF" }
            for page in pages { document.insert(page, at: count) }
            importedURLs.formUnion(urls); selection = []; changed(); status = "\(count) pages ready. Originals stay unchanged."; error = nil
            if isOpeningOriginal { hasUnsavedChanges = false }
        } catch { self.error = error.localizedDescription }
    }
    func rotate() { edit { for i in indices { if let p = document.page(at: i) { p.rotation = (p.rotation + 90) % 360 } } } }
    func delete() {
        guard !selection.isEmpty, selection.count < count else { error = "Select pages to remove and keep at least one page."; return }
        edit { for i in selection.sorted(by: >) { document.removePage(at: i) }; selection = [] }
    }
    func move(_ from: Int, before target: Int) {
        guard from != target, (0..<count).contains(from), (0...count).contains(target) else { return }
        edit { guard let page = document.page(at: from) else { return }; document.removePage(at: from); let destination = target > from ? target - 1 : target; document.insert(page, at: destination); selection = [destination] }
    }
    private func edit(_ operation: () -> Void) {
        guard !busy else { return }
        do { try checkpoint(); operation(); changed(); status = "Changes ready. Save As to export a copy." } catch { self.error = error.localizedDescription }
    }
    static func parseRange(_ text: String, count: Int) throws -> Set<Int> {
        var result = Set<Int>()
        for component in text.split(separator: ",", omittingEmptySubsequences: false) {
            let parts = component.trimmingCharacters(in: .whitespaces).split(separator: "-", omittingEmptySubsequences: false)
            guard (1...2).contains(parts.count), let first = Int(parts[0].trimmingCharacters(in: .whitespaces)), first >= 1, first <= count else { throw CompressionEngine.failure("Use page numbers such as 1–3, 5 (type a hyphen for ranges).") }
            let last = parts.count == 2 ? Int(parts[1].trimmingCharacters(in: .whitespaces)) : first
            guard let last, last >= first, last <= count else { throw CompressionEngine.failure("Page range is outside this document.") }
            result.formUnion((first...last).map { $0 - 1 })
        }
        return result
    }
    func applyRange() { do { selection = try Self.parseRange(range, count: count); error = nil } catch { self.error = error.localizedDescription } }
    func clear() { document = PDFDocument(); selection = []; undoStack = []; redoStack = []; source = nil; importedURLs = []; name = "Untitled PDF"; changed(); hasUnsavedChanges = false; status = "Drop a PDF to begin."; flushRecovery() }
    @discardableResult func saveAs(history: HistoryStore) -> Bool {
        guard count > 0, !busy else { return false }
        let panel = NSSavePanel(); panel.allowedContentTypes = [.pdf]; panel.nameFieldStringValue = name + "_WizLab.pdf"
        guard panel.runModal() == .OK, let url = panel.url else { return false }
        do { try save(to: url, history: history); return true }
        catch { self.error = error.localizedDescription; return false }
    }
    func save(to url: URL, history: HistoryStore) throws {
        guard count > 0, !busy else { throw CompressionEngine.failure("No document is ready to save.") }
        guard !importedURLs.map({ $0.standardizedFileURL.resolvingSymlinksInPath() }).contains(url.standardizedFileURL.resolvingSymlinksInPath()) else { throw CompressionEngine.failure("Choose a different filename to preserve the original.") }
        let data = try (showCompressed ? compressed ?? PDFToolsEngine.data(document) : PDFToolsEngine.data(document))
        try data.write(to: url, options: .atomic)
        outputs = [url]; status = "Saved \(url.lastPathComponent)."; hasUnsavedChanges = false
        history.add(tool: "PDF Workspace", input: source ?? url, output: url, result: "Saved \(count) pages", before: 0, after: data.count)
    }
    enum CloseChoice { case save, discard, cancel }
    @discardableResult func closeDocument(_ choice: CloseChoice, save: () -> Bool = { false }) -> Bool {
        guard !busy else { return false }
        switch choice {
        case .cancel: return false
        case .save: guard save() else { return false }
        case .discard: break
        }
        clear(); return true
    }
    func compress() {
        guard count > 0, !busy else { return }
        do {
            let bytes = try PDFToolsEngine.data(document), quality = compressQuality, resolution = compressResolution, maxSide = compressMaxSide
            compressionOriginalBytes = bytes.count
            busy = true; status = "Preparing compression preview…"; error = nil
            Task {
                do {
                    let result = try await Task.detached {
                        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".pdf")
                        defer { try? FileManager.default.removeItem(at: url) }
                        try bytes.write(to: url)
                        return try CompressionEngine.pdf(url, quality: quality, resolution: resolution, maxSide: maxSide)
                    }.value
                    compressed = result.count < bytes.count ? result : bytes
                    previewDocument = PDFDocument(data: compressed!); showCompressed = true; hasUnsavedChanges = true; revision = UUID()
                    status = "\(bytes.count.formatted()) → \(compressed!.count.formatted()) bytes · \(Int(100 * (1 - Double(compressed!.count) / Double(bytes.count))))% smaller. Save As to keep the result."
                } catch { self.error = error.localizedDescription; status = "Compression failed. Your document is unchanged." }
                busy = false
            }
        } catch { self.error = error.localizedDescription }
    }
    func export(policy: OutputPolicy, history: HistoryStore) {
        guard count > 0, !busy else { return }
        if action == .split && groupedSplit { exportGroups(policy: policy, history: history); return }
        do {
            let data = try PDFToolsEngine.data(document), pages = indices, action = action, format = format, name = name, input = source
            busy = true; outputs = []; status = "Exporting \(pages.count) pages…"; error = nil
            Task {
                let result: ([URL], String?) = await Task.detached {
                    var urls: [URL] = []
                    do {
                        guard let doc = PDFDocument(data: data) else { throw CompressionEngine.failure("Cannot read workspace PDF.") }
                        for i in pages {
                            guard let page = doc.page(at: i) else { continue }
                            let bytes: Data
                            if action == .split { let one = PDFDocument(); one.insert(page, at: 0); bytes = try PDFToolsEngine.data(one) }
                            else { bytes = try PDFToolsEngine.render(page, format: format) }
                            urls.append(try policy.save(bytes, stem: name + "_page_\(i + 1)", ext: action == .split ? "pdf" : format == "JPEG" ? "jpg" : "png"))
                        }
                        return (urls, nil)
                    } catch { return (urls, error.localizedDescription) }
                }.value
                outputs = result.0; error = result.1; busy = false; status = "\(outputs.count) files saved." + (error == nil ? "" : " Export stopped; completed files were kept.")
                for url in outputs { history.add(tool: action.rawValue, input: input ?? url, output: url, result: "Exported page", before: data.count, after: PDFToolsEngine.fileSize(url)) }
            }
        } catch { self.error = error.localizedDescription }
    }
}


private struct WorkbenchCanvas: NSViewRepresentable {
    @ObservedObject var model: PDFWorkspaceModel
    let document: PDFDocument
    @ObservedObject var reader: PDFReaderState
    @ObservedObject var editor: PDFEditState
    let editEnabled: Bool
    func makeNSView(context: Context) -> WizPDFEditView {
        PDFInkText.warmUp()
        let view=WizPDFEditView();view.autoScales=true;view.minScaleFactor=0.1;view.maxScaleFactor=8;view.displayMode = .singlePageContinuous;view.backgroundColor = .underPageBackgroundColor
        view.document=document;view.model=model;view.editing=editor;view.editingEnabled=editEnabled
        DispatchQueue.main.async { reader.attach(view) };return view
    }
    func updateNSView(_ view: WizPDFEditView, context: Context) {
        if view.document !== document { view.cancelInlineEditor();view.document=document;DispatchQueue.main.async { reader.attach(view) } }
        if !editEnabled { view.cancelInlineEditor() }
        view.editingEnabled=editEnabled;view.needsDisplay=true
        view.applyInlineStyle(editor.inlineStyle)
        view.setObjectOutlines(editEnabled && editor.tool == .original)
    }
}
/// Page thumbnails made once per document version and size, so scrolling, selecting and hovering stay smooth.
@MainActor final class PDFThumbnailCache {
    static let shared = PDFThumbnailCache()
    private let cache = NSCache<NSString, NSImage>()
    init() { cache.countLimit = 600 }
    func image(_ page: PDFPage, size: NSSize, version: UUID) -> NSImage {
        let key = "\(ObjectIdentifier(page).hashValue)-\(Int(size.width))x\(Int(size.height))-\(page.rotation)-\(version.uuidString)" as NSString
        if let hit = cache.object(forKey: key) { return hit }
        let image = page.thumbnail(of: size, for: .mediaBox)
        cache.setObject(image, forKey: key)
        return image
    }
}

enum PDFWorkspaceTool: String, CaseIterable, Identifiable {
    /// Merge and Organize are one tool: add PDFs and arrange their pages in one grid.
    case edit="Edit", organize="Merge & Organize", compress="Compress", convert="Convert"
    var id: String { rawValue }
    var icon: String { switch self { case .edit:return "square.and.pencil";case .organize:return "square.grid.2x2";case .compress:return "arrow.down.right.and.arrow.up.left";case .convert:return "arrow.triangle.2.circlepath" } }
}
/// Annotate tool shortcuts (Preview-style ⌃⌘ letters). They work from any tab and open Annotate.
/// ⌃⌘D (Look Up), ⌃⌘F (full screen) and ⌃⌘Q (lock screen) belong to macOS and are not used.
enum PDFAnnotateShortcut {
    struct Entry { let tool: PDFEditTool; let style: Int?; let key: Character; let title: String; let icon: String; var label: String { "⌃⌘\(String(key).uppercased())" } }
    static let all: [Entry] = [
        Entry(tool: .select, style: nil, key: "v", title: "Select", icon: "cursorarrow"),
        Entry(tool: .highlight, style: 0, key: "h", title: "Highlight", icon: "highlighter"),
        Entry(tool: .highlight, style: 1, key: "u", title: "Underline mark", icon: "underline"),
        Entry(tool: .highlight, style: 2, key: "s", title: "Strikethrough mark", icon: "strikethrough"),
        Entry(tool: .note, style: nil, key: "n", title: "Comment", icon: "text.bubble"),
        Entry(tool: .rectangle, style: nil, key: "r", title: "Rectangle", icon: "rectangle"),
        Entry(tool: .ellipse, style: nil, key: "o", title: "Ellipse", icon: "circle"),
        Entry(tool: .arrow, style: nil, key: "a", title: "Arrow", icon: "arrow.up.right"),
        Entry(tool: .pen, style: nil, key: "p", title: "Draw", icon: "pencil.tip"),
    ]
    /// The shortcut shown in a tool's tooltip ("⌃⌘H").
    static func label(_ tool: PDFEditTool, style: Int? = nil) -> String? {
        all.first { $0.tool == tool && (style == nil || $0.style == nil || $0.style == style) }?.label
    }
}

enum PDFEditTab: String, CaseIterable, Identifiable {
    case annotate="Annotate", insert="Insert", editText="Edit Text"
    var id: String { rawValue }
    var icon: String { switch self { case .annotate:return "highlighter";case .insert:return "plus.rectangle.on.rectangle";case .editText:return "character.cursor.ibeam" } }
    /// Annotate is only for marking up: select, highlight, comment, shapes and drawing. Text editing lives in Edit Text.
    var tools: [PDFEditTool] { switch self { case .annotate:return [.select,.highlight,.note,.rectangle,.ellipse,.arrow,.pen];case .insert:return [.text];case .editText:return [.original] } }
}
struct PDFWorkspaceView: View {
    @ObservedObject var model: PDFWorkspaceModel
    @EnvironmentObject var preferences: AppPreferences
    @EnvironmentObject var history: HistoryStore
    @EnvironmentObject var state: UtilityState
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @StateObject private var reader=PDFReaderState()
    @StateObject private var editor=PDFEditState()
    @StateObject private var comparison=PDFCompareState()
    @State private var tool: PDFWorkspaceTool = .edit
    @State private var showPages=true
    @State private var optionsOpen=false
    @State private var shortcutsOpen=false
    @State private var searchOpen=false
    @State private var confirmClear=false
    @State private var confirmClose=false
    @State private var search=""
    @State private var matches:[PDFSelection]=[]
    @State private var matchIndex=0
    @State private var zoom:Double=1
    @State private var splitOpen=false
    @State private var compressWork:DispatchWorkItem?
    @State private var convertTarget:PDFConvertTarget = .docx
    @State private var convertSelected=false
    @State private var convertOCR=true
    @State private var stamp=PDFICStamp()
    @State private var stampColor=Color.red
    @State private var stampPreview:PDFDocument?
    @State private var stampOpen=false
    @State private var ocrOpen=false
    @State private var redactConfirm=false
    @State private var editTab: PDFEditTab = .annotate
    @State private var thumbWidth: Double = 140
    @State private var pageField = "1"
    @State private var fontListOpen=false
    @State private var fontSearch=""
    @State private var colorOpen=false
    @AppStorage("WizLab.savedColors") private var savedColors=""
    @State private var markColorOpen=false
    @State private var styledAnnotation:ObjectIdentifier?
    @State private var commentWork:DispatchWorkItem?
    /// Short, calm animation for interface changes; none when Reduce Motion is on.
    private var motion:Animation? { reduceMotion ? nil:.easeInOut(duration:0.2) }
    private var comparing:Bool { tool == .compress && model.previewDocument != nil }
    var body: some View {
        VStack(spacing:0) {
            toolbar
            Divider()
            if tool == .edit && model.count > 0 { editSubToolbar.transition(.opacity);Divider() }
            HStack(spacing:8) {
                HStack(spacing:10) {
                    Label(model.count == 0 ? "Untitled PDF" : model.name,systemImage:"doc.text").font(.system(size:12,weight:.medium)).lineLimit(1)
                    if model.hasUnsavedChanges { Circle().fill(.secondary).frame(width:6,height:6).accessibilityLabel("Unsaved changes") }
                    if model.count > 0 {
                        Button(action:requestClose) { Image(systemName:"xmark").font(.system(size:10,weight:.semibold)).frame(width:28,height:28).contentShape(Rectangle()) }
                            .buttonStyle(.plain).disabled(model.busy).accessibilityLabel("Close PDF tab").fastHelp("Close PDF tab")
                    }
                }.padding(.leading,14).padding(.trailing,6).frame(height:38)
                    .background(preferences.accent.opacity(0.10),in:UnevenRoundedRectangle(topLeadingRadius:7,topTrailingRadius:7))
                Spacer()
                if model.busy { ProgressView().controlSize(.small) }
                Text(model.status).font(.caption).foregroundStyle(.secondary).lineLimit(1).fastHelp(model.status)
                Text(model.recoveryStatus).font(.caption2).foregroundStyle(.tertiary).lineLimit(1)
            }.padding(.horizontal,12).padding(.top,7)
            Divider()
            HStack(spacing:0) {
                if showsThumbnails { thumbnailSidebar.frame(width:thumbWidth+56);Divider() }
                mainCanvas.frame(maxWidth:.infinity,maxHeight:.infinity)
                    .overlay(alignment:.bottom) { bottomDock.padding(.bottom,18).transition(.move(edge:.bottom).combined(with:.opacity)) }
                if tool == .edit && model.count > 0 { Divider();Group { if editTab == .annotate { annotationPanel } else { textStylesPanel } }.frame(width:300).transition(.move(edge:.trailing).combined(with:.opacity)) }
                if tool == .compress && model.count > 0 { Divider();compressionPanel.frame(width:300).transition(.move(edge:.trailing).combined(with:.opacity)) }
                if tool == .convert { Divider();convertPanel.frame(width:300).transition(.move(edge:.trailing).combined(with:.opacity)) }
            }.animation(motion,value:tool).animation(motion,value:editTab).animation(motion,value:showsThumbnails).animation(motion,value:model.count == 0)
        }.background(StudioBackground())
        .background(shortcutBindings.frame(width:0,height:0).opacity(0))
        .dropDestination(for:URL.self) { urls,_ in model.add(urls);return !model.busy }
        .onAppear { if editTab == .annotate && editor.tool == .original { editor.tool = .select }; route() }.onChange(of:state.selected) { _,_ in route() }
        // A PDF that has just been opened starts in Annotate.
        .onChange(of:model.count) { old,new in if old == 0 && new > 0 && tool == .edit { selectTab(.annotate) } }
        .onChange(of:model.revision) { _,_ in
            matches=[];reader.view?.highlightedSelections=[];stampPreview=nil;editor.original=nil;editor.picture=nil
            // Keep a selected mark while it is still on a page of this document (after changing its colour or comment).
            if editor.selected?.page?.document !== model.document { editor.selected=nil;styledAnnotation=nil }
        }
        .onReceive(NotificationCenter.default.publisher(for:.PDFViewScaleChanged)) { notification in
            if let v=notification.object as? PDFView, v === reader.view || v === comparison.before { zoom=Double(v.scaleFactor) }
        }
        .alert("PDF Tools",isPresented:Binding(get:{model.error != nil},set:{if !$0 {model.error=nil}})) { Button("OK") {model.error=nil} } message:{Text(model.error ?? "")}
        .alert("Save changes before closing?",isPresented:$confirmClose) {
            Button("Save") {saveAndClose()}
            Button("Discard",role:.destructive) {finishClose(.discard)}
            Button("Cancel",role:.cancel) {}
        } message: {Text("Save a new copy of this PDF, discard workspace changes, or continue editing.")}
        .confirmationDialog("Start a new document? Unsaved workspace changes will be discarded.",isPresented:$confirmClear) { Button("New document",role:.destructive) { model.clear() } }
        .confirmationDialog("Redact selected text?",isPresented:$redactConfirm) {
            Button("Redact and rasterize copy",role:.destructive) {redact()}
        } message: {Text("All pages become images. Selected text is removed from the exported copy, along with all selectable text and annotations. Undo remains available in this workspace.")}
        .onExitCommand { optionsOpen=false;shortcutsOpen=false;searchOpen=false;stampOpen=false;ocrOpen=false }
    }
    private var showsThumbnails:Bool { model.count > 0 && tool != .organize && !state.pdfFocus && showPages }
    private var toolbar:some View {
        HStack(spacing:0) {
            HStack(spacing:4) {
                ForEach(PDFWorkspaceTool.allCases) { item in
                    Button { withAnimation(motion) {select(item)} } label: {
                        Image(systemName:item.icon).font(.system(size:14,weight:.medium)).frame(width:34,height:34)
                            .foregroundStyle(tool == item ? preferences.accent:.secondary)
                            .background(tool == item ? preferences.accent.opacity(0.16):.clear,in:RoundedRectangle(cornerRadius:8))
                    }.buttonStyle(.plain).fastHelp(item.rawValue).accessibilityLabel(item.rawValue).accessibilityAddTraits(tool == item ? .isSelected:[])
                }
            }.padding(4).background(Color.primary.opacity(0.05),in:RoundedRectangle(cornerRadius:11)).overlay(RoundedRectangle(cornerRadius:11).stroke(Color.primary.opacity(0.12)))
            Button { showPages.toggle() } label: {
                Image(systemName:"sidebar.left").font(.system(size:19)).foregroundStyle(showPages ? preferences.accent:.secondary).frame(width:46,height:46)
            }.buttonStyle(.plain).fastHelp(showPages ? "Hide thumbnails · ⌥⌘T":"Show thumbnails · ⌥⌘T").accessibilityLabel("Toggle thumbnails").padding(.leading,12)
            if tool == .edit {
                Divider().frame(height:64).padding(.leading,12)
                ForEach(PDFEditTab.allCases) { tab in
                    Button { withAnimation(motion) {selectTab(tab)} } label: {
                        VStack(spacing:5) { Image(systemName:tab.icon).font(.system(size:16,weight:.medium));Text(tab.rawValue).font(.system(size:12)) }
                            .foregroundStyle(editTab == tab ? preferences.accent:.secondary).frame(width:96,height:64).contentShape(Rectangle())
                            .background(editTab == tab ? preferences.accent.opacity(0.07):.clear)
                    }.buttonStyle(.plain).accessibilityLabel(tab.rawValue).accessibilityAddTraits(editTab == tab ? .isSelected:[])
                    Divider().frame(height:64)
                }
            } else {
                Divider().frame(height:24).padding(.horizontal,12)
                Button(action:model.undo) {Image(systemName:"arrow.uturn.backward")}.disabled(model.undoStack.isEmpty || model.busy).fastHelp("Undo · ⌘Z")
                Button(action:model.redo) {Image(systemName:"arrow.uturn.forward")}.disabled(model.redoStack.isEmpty || model.busy).fastHelp("Redo · ⇧⌘Z")
            }
            Spacer(minLength:16)
            HStack(spacing:12) {
                Button {searchOpen.toggle()} label:{Image(systemName:"magnifyingglass")}.fastHelp("Find text · ⌘F").popover(isPresented:$searchOpen) { HStack {TextField("Find text…",text:$search).onSubmit(find);Button("Next",action:find)}.padding().frame(width:320) }
                Button {shortcutsOpen.toggle()} label:{Image(systemName:"keyboard")}.fastHelp("Shortcuts · ⌘/").popover(isPresented:$shortcutsOpen) { shortcutSheet }
                Button {state.pdfFocus.toggle()} label:{Image(systemName:state.pdfFocus ? "arrow.down.right.and.arrow.up.left":"arrow.up.left.and.arrow.down.right")}.fastHelp("Focus Mode · ⇧⌘F")
                Button {confirmClear=true} label:{Image(systemName:"doc.badge.plus")}.fastHelp("New document · ⌘N").disabled(model.busy)
                Button {model.choose()} label:{Image(systemName:"plus")}.fastHelp("Add PDF · ⌘O").disabled(model.busy)
                if tool == .compress { Button(action:model.compress) {Image(systemName:"arrow.triangle.2.circlepath")}.disabled(model.count == 0 || model.busy).fastHelp("Preview compression") }
                if tool == .convert || (tool == .organize && model.action == .split) {
                    Button {model.export(policy:preferences.policy,history:history)} label:{Image(systemName:"square.and.arrow.up")}.disabled(model.count == 0 || model.busy).fastHelp("Export selected pages")
                }
            }
        }.buttonStyle(PDFToolbarButton()).padding(.horizontal,16).frame(height:64)
    }
    private func selectTab(_ tab:PDFEditTab) { (reader.view as? WizPDFEditView)?.commitInlineEditor();editTab=tab;editor.tool=tab.tools.first ?? .original }
    /// Annotate shortcuts work from any tab: they open Annotate and pick the tool. Highlight also marks text already selected.
    private func useAnnotateTool(_ entry:PDFAnnotateShortcut.Entry) {
        guard model.count > 0, !model.busy else {return}
        if tool != .edit {select(.edit)}
        if editTab != .annotate {selectTab(.annotate)}
        editor.tool=entry.tool
        if let style=entry.style {editor.markStyle=style}
        if entry.tool == .highlight {(reader.view as? WizPDFEditView)?.markCurrentSelection()}
    }
    private func subButton(_ title:String,_ icon:String,active:Bool=false,shortcut:String?=nil,action:@escaping()->Void)->some View {
        Button(action:action) {
            Image(systemName:icon).font(.system(size:17,weight:.medium)).frame(width:42,height:42)
                .foregroundStyle(active ? preferences.accent:.secondary)
                .background(active ? preferences.accent.opacity(0.10):.clear,in:RoundedRectangle(cornerRadius:7))
                .overlay(RoundedRectangle(cornerRadius:7).stroke(active ? preferences.accent:.clear,lineWidth:1.5))
        }.buttonStyle(.plain).animation(motion,value:active).fastHelp(shortcut.map{"\(title) · \($0)"} ?? title).accessibilityLabel(title)
        .accessibilityHint(shortcut.map{"Shortcut \($0)"} ?? "").accessibilityAddTraits(active ? .isSelected:[])
    }
    private var editSubToolbar:some View {
        HStack(spacing:14) {
            switch editTab {
            case .editText:
                subButton("Edit text — click a line, type, Enter applies","character.cursor.ibeam",active:editor.tool == .original) {editor.tool = .original}
                subButton(editor.original?.image == true ? "Replace selected image…":"Insert image…","photo") {insertImage(replace:editor.original?.image == true)}
                Divider().frame(height:26)
                subButton("Add text — click on the page and type","textformat",active:editor.tool == .text) {editor.tool = .text}
                subButton("Select text or added items","cursorarrow",active:editor.tool == .select) {editor.tool = .select}
                Divider().frame(height:26)
                subButton("Redact selected text… (select it with the arrow first)","rectangle.inset.filled") {redactConfirm=true}
                subButton("Copy page text (OCR)","text.viewfinder") {ocr()}.popover(isPresented:$ocrOpen) {VStack(alignment:.leading) {Text("Recognized text · review before use").font(.headline);TextEditor(text:$editor.ocrText);Button("Copy text") {NSPasteboard.general.clearContents();NSPasteboard.general.setString(editor.ocrText,forType:.string)}}.padding().frame(width:480,height:420)}
            case .annotate:
                subButton("Select — click a mark to change or delete it","cursorarrow",active:editor.tool == .select,shortcut:PDFAnnotateShortcut.label(.select)) {editor.tool = .select}
                subButton("Highlight — drag across text","highlighter",active:editor.tool == .highlight,shortcut:PDFAnnotateShortcut.label(.highlight,style:0)) {editor.tool = .highlight;(reader.view as? WizPDFEditView)?.markCurrentSelection()}
                subButton("Comment — click where it goes","text.bubble",active:editor.tool == .note,shortcut:PDFAnnotateShortcut.label(.note)) {editor.tool = .note}
                Divider().frame(height:26)
                ForEach([PDFEditTool.rectangle,.ellipse,.arrow]) { item in subButton(item.rawValue,item.icon,active:editor.tool == item,shortcut:PDFAnnotateShortcut.label(item)) {editor.tool=item} }
                subButton("Draw","pencil.tip",active:editor.tool == .pen,shortcut:PDFAnnotateShortcut.label(.pen)) {editor.tool = .pen}
            case .insert:
                subButton("Text box","textformat",active:editor.tool == .text) {editor.tool = .text}
                subButton("Image or signature…","photo.badge.plus") {insertImage(replace:false)}
                subButton("Draw signature","signature",active:editor.tool == .pen) {editor.tool = .pen}
                subButton("Palang IC watermark","person.text.rectangle") {stampOpen=true}.popover(isPresented:$stampOpen) {stampPanel.frame(width:450,height:680).fastTooltips()}
            }
        }.frame(maxWidth:.infinity).frame(height:58)
    }
    private var thumbnailSidebar:some View {
        VStack(spacing:12) {
            HStack(spacing:10) {
                Button {thumbWidth=max(90,thumbWidth-25)} label:{Image(systemName:"minus")}
                Slider(value:$thumbWidth,in:90...240).accessibilityLabel("Thumbnail size")
                Button {thumbWidth=min(240,thumbWidth+25)} label:{Image(systemName:"plus")}
            }.buttonStyle(.borderless).padding(.horizontal,14).padding(.top,14)
            ScrollView { LazyVStack(spacing:18) { ForEach(0..<model.count,id:\.self) { thumbnail($0) } }.padding(.vertical,8) }
        }
    }
    private func thumbnail(_ i:Int)->some View {
        let current = reader.page == i+1 || model.selection.contains(i)
        return VStack(spacing:6) {
            if let page=model.document.page(at:i) {
                Image(nsImage:PDFThumbnailCache.shared.image(page,size:NSSize(width:(thumbWidth*2/40).rounded(.up)*40,height:(thumbWidth*2.6/40).rounded(.up)*40),version:model.revision)).resizable().scaledToFit().frame(width:thumbWidth)
                    .overlay(Rectangle().stroke(current ? preferences.accent:Color.primary.opacity(0.15),lineWidth:current ? 2:1))
                    .shadow(color:.black.opacity(0.08),radius:3,y:1)
            }
            Text("\(i+1)").font(.callout.monospacedDigit()).foregroundStyle(current ? preferences.accent:.secondary)
        }.contentShape(Rectangle()).accessibilityLabel("Page \(i+1)")
        .onTapGesture {if NSEvent.modifierFlags.contains(.command) {if model.selection.contains(i){model.selection.remove(i)}else{model.selection.insert(i)}}else{model.selection=[i]};reader.go(to:i+1)}
    }
    private var pageNavigator:some View {
        HStack(spacing:14) {
            Button(action:reader.previous) {Image(systemName:"chevron.up")}.fastHelp("Previous page").disabled(reader.page <= 1)
            Button(action:reader.next) {Image(systemName:"chevron.down")}.fastHelp("Next page").disabled(reader.page >= reader.pageCount)
            TextField("",text:$pageField).textFieldStyle(.plain).multilineTextAlignment(.center).frame(width:44).padding(.vertical,6)
                .background(Color.white.opacity(0.14),in:RoundedRectangle(cornerRadius:6)).accessibilityLabel("Page number")
                .onSubmit {if let n=Int(pageField) {reader.go(to:min(max(1,n),reader.pageCount))};pageField="\(reader.page)"}
            Text("/ \(reader.pageCount)").monospacedDigit()
            Rectangle().fill(Color.white.opacity(0.25)).frame(width:1,height:22)
            Button {setZoom(zoom/1.2)} label:{Image(systemName:"minus.circle")}.fastHelp("Zoom out · ⌘-")
            Button {setZoom(zoom*1.2)} label:{Image(systemName:"plus.circle")}.fastHelp("Zoom in · ⌘+")
            Text("\(Int((zoom*100).rounded()))%").monospacedDigit().frame(width:64).padding(.vertical,6).background(Color.white.opacity(0.14),in:RoundedRectangle(cornerRadius:6))
            Button(action:fitWidth) {Image(systemName:"arrow.left.and.right")}.fastHelp("Fit width")
            Button(action:fit) {Image(systemName:"doc.viewfinder")}.fastHelp("Fit page · ⇧⌘0")
            Button {searchOpen.toggle()} label:{Image(systemName:"magnifyingglass")}.fastHelp("Find text · ⌘F")
            Rectangle().fill(Color.white.opacity(0.25)).frame(width:1,height:22)
            primaryButton
        }.font(.system(size:15)).foregroundStyle(.white).buttonStyle(.plain)
        .padding(.horizontal,18).frame(height:50).background(Color.black.opacity(0.8),in:RoundedRectangle(cornerRadius:10)).shadow(color:.black.opacity(0.25),radius:10,y:4)
        .onAppear {pageField="\(max(1,reader.page))"}.onChange(of:reader.page) {_,page in pageField="\(page)"}
        .onReceive(NotificationCenter.default.publisher(for:.PDFViewPageChanged)) {n in if let v=n.object as? PDFView,v === reader.view {reader.refresh()}}
    }
    private func fitWidth() {
        guard let v=reader.view,let p=v.currentPage else{return}
        let w=p.bounds(for:v.displayBox).width;guard w>0 else{return}
        setZoom(Double((v.bounds.width-40)/w))
    }
    @ViewBuilder private var mainCanvas:some View {
        if model.count == 0 {
            StudioDropArea(title:"Drop PDFs here",detail:tool == .organize ? "Add PDFs to merge them, then drag their pages into order." : "Open a PDF to start working.",symbol:"doc.badge.plus",choose:{model.choose()},add:model.add).padding(30)
        } else if tool == .organize {
            ScrollView {
                LazyVGrid(columns:[GridItem(.adaptive(minimum:135))],spacing:18) {
                    ForEach((0..<model.count).compactMap{model.document.page(at:$0)},id:\.self) { page in pageCard(model.document.index(for:page),large:true) }
                    // Adds more PDFs at the end; pages dropped here move to the end.
                    Button {model.choose()} label:{
                        VStack(spacing:8) {Image(systemName:"plus").font(.title2);Text("Add PDF").font(.caption)}
                            .frame(maxWidth:.infinity,minHeight:180).foregroundStyle(preferences.accent)
                            .background(preferences.accent.opacity(0.05),in:RoundedRectangle(cornerRadius:8))
                            .overlay(RoundedRectangle(cornerRadius:8).stroke(preferences.accent.opacity(0.4),style:StrokeStyle(lineWidth:1,dash:[5])))
                    }.buttonStyle(.plain).fastHelp("Add PDFs at the end · drop pages here to move them to the end").disabled(model.busy)
                    .dropDestination(for:String.self) { values,_ in movePage(values,to:model.count) }
                }.padding(22).padding(.bottom,76).animation(reduceMotion ? nil:.easeInOut(duration:0.2),value:model.revision)
            }
        } else if comparing,let result=model.previewDocument {
            VStack(spacing:0) {
                HStack {
                    Text("Before · "+ByteCountFormatter.string(fromByteCount:Int64(model.compressionOriginalBytes),countStyle:.file)).frame(maxWidth:.infinity)
                    Text("After · "+ByteCountFormatter.string(fromByteCount:Int64(model.compressed?.count ?? 0),countStyle:.file)).frame(maxWidth:.infinity)
                }.font(.caption.bold()).padding(10)
                PDFComparisonCanvas(original:model.document,compressed:result,sync:comparison)
            }
        } else {
            WorkbenchCanvas(model:model,document:model.document,reader:reader,editor:editor,editEnabled:tool == .edit)
        }
    }
    private var options:some View {
        ScrollView { VStack(alignment:.leading,spacing:14) {
            Text(tool.rawValue).font(.headline)
            if tool == .compress {
                Picker("Quality",selection:$model.screen) {Text("Balanced").tag(false);Text("Small size").tag(true)}
                Button("Preview compression",action:model.compress)
                Toggle("Save compressed result",isOn:$model.showCompressed).disabled(model.compressed == nil)
            } else if tool == .convert {
                Picker("Convert to",selection:$model.format) {Text("PNG").tag("PNG");Text("JPEG").tag("JPEG")}
                Button("Add images to PDF") {model.choose(images:true)}
                selectionOptions
                Button("Export images") {model.export(policy:preferences.policy,history:history)}
            } else {
                selectionOptions
                Button("Rotate selected pages",action:model.rotate)
                Button("Remove selected pages",role:.destructive,action:model.delete).disabled(model.selection.isEmpty || model.selection.count == model.count)
                Divider()
                Toggle("Split into named groups",isOn:$model.groupedSplit)
                if model.groupedSplit {TextField("1-3, 4-8",text:$model.groupRanges);TextEditor(text:$model.groupNames).frame(height:70);Text("Optional output names, one per line").font(.caption)}
                Button("Export split PDFs") {model.action = .split;model.export(policy:preferences.policy,history:history)}
            }
        }.padding(18) }.disabled(model.busy)
    }
    private var selectionOptions:some View {
        VStack(alignment:.leading,spacing:10) {
            TextField("Pages: 1-3, 5",text:$model.range).onSubmit(model.applyRange)
            Button("Select range",action:model.applyRange)
            HStack {Button("All") {model.selection=Set(0..<model.count)};Button("Clear") {model.selection=[]}}
            Text("\(model.indices.count) pages to export").font(.caption)
        }
    }
    private static let swatches:[Color]=[.black,Color(red:0.05,green:0.2,blue:0.45),Color(red:0.85,green:0.15,blue:0.15),Color(red:0.1,green:0.5,blue:0.25),Color(red:0.95,green:0.6,blue:0.1),.gray]
    private func styleButton(_ icon:String,_ title:String,on:Bool,action:@escaping()->Void)->some View {
        Button {withAnimation(motion) {action()}} label: {
            Image(systemName:icon).font(.system(size:18,weight:.medium)).frame(width:46,height:42)
                .foregroundStyle(on ? preferences.accent:.primary.opacity(0.75))
                .background(on ? preferences.accent.opacity(0.10):.clear,in:RoundedRectangle(cornerRadius:6))
                .overlay(RoundedRectangle(cornerRadius:6).stroke(on ? preferences.accent:.clear,lineWidth:1.5))
        }.buttonStyle(.plain).fastHelp(title).accessibilityLabel(title).accessibilityAddTraits(on ? .isSelected:[])
    }
    /// Searchable list of the font families installed on this Mac.
    private var fontList:some View {
        let families=LocalFonts.familyNames.filter{fontSearch.isEmpty || $0.localizedCaseInsensitiveContains(fontSearch)}
        return VStack(alignment:.leading,spacing:8) {
            TextField("Search \(LocalFonts.familyNames.count) fonts",text:$fontSearch).textFieldStyle(.roundedBorder)
            List(families,id:\.self) {family in
                Button {
                    if let face=LocalFonts.face(family:family,weight:editor.bold ? 0.4:0,italic:editor.italic) {editor.choose(face)}
                    fontListOpen=false
                } label:{
                    HStack {
                        Text(family).font(.custom(family,size:14)).lineLimit(1)
                        Spacer()
                        if family == editor.face.familyName {Image(systemName:"checkmark").foregroundStyle(preferences.accent)}
                    }.contentShape(Rectangle())
                }.buttonStyle(.plain).accessibilityLabel(family)
            }.listStyle(.plain)
        }.padding(12).frame(width:300,height:440)
    }
    private var textStylesPanel:some View {
        VStack(spacing:0) {
            ScrollView { VStack(alignment:.leading,spacing:18) {
                Text("Text Styles").font(.title3.weight(.semibold))
                if editor.original != nil && !editor.detectedFont.isEmpty {
                    Label(editor.detectedFont,systemImage:editor.original?.ocr == true ? "text.viewfinder":"textformat")
                        .font(.caption).foregroundStyle(.secondary).fixedSize(horizontal:false,vertical:true).accessibilityLabel("Detected font: \(editor.detectedFont)")
                }
                HStack(spacing:10) {
                    Button {fontSearch="";fontListOpen=true} label:{
                        HStack(spacing:4) {Text(editor.face.familyName).lineLimit(1);Spacer(minLength:2);Image(systemName:"chevron.up.chevron.down").font(.caption2).foregroundStyle(.secondary)}
                            .padding(.horizontal,8).frame(maxWidth:.infinity,minHeight:26).contentShape(Rectangle())
                            .background(Color(nsColor:.controlBackgroundColor),in:RoundedRectangle(cornerRadius:6)).overlay(RoundedRectangle(cornerRadius:6).stroke(Color.primary.opacity(0.18)))
                    }.buttonStyle(.plain).fastHelp("Font family · every font installed on this Mac").accessibilityLabel("Font family, \(editor.face.familyName)")
                    .popover(isPresented:$fontListOpen,arrowEdge:.leading) {fontList}
                    HStack(spacing:2) {
                        TextField("Size",value:$editor.size,format:.number.precision(.fractionLength(0...2))).textFieldStyle(.roundedBorder).frame(width:58).accessibilityLabel("Font size")
                        Menu { ForEach([8,9,10,11,12,14,16,18,20,24,28,32,36,48,72],id:\.self) {v in Button("\(v)") {editor.size=Double(v)}} } label:{EmptyView()}.menuStyle(.borderlessButton).frame(width:22).accessibilityLabel("Font size presets")
                    }
                }
                HStack(spacing:10) {
                    Menu {
                        ForEach(LocalFonts.members(of:editor.face.familyName),id:\.postScriptName) {member in
                            Button(member.style) {editor.choose(FontFace(postScriptName:member.postScriptName,opticalSize:editor.opticalSize))}
                        }
                    } label:{Text(editor.face.styleName)}.frame(maxWidth:.infinity).fastHelp("Font style (weight and slant)").accessibilityLabel("Font style, \(editor.face.styleName)")
                    HStack(spacing:3) {
                        Image(systemName:"arrow.left.and.right.text.vertical").font(.caption).foregroundStyle(.secondary)
                        TextField("Spacing",value:$editor.tracking,format:.number.precision(.fractionLength(0...2))).textFieldStyle(.roundedBorder).frame(width:58)
                    }.fastHelp("Character spacing in points").accessibilityElement(children:.combine).accessibilityLabel("Character spacing")
                }
                HStack(spacing:12) {
                    styleButton("bold","Bold",on:editor.bold) {editor.bold.toggle()}
                    styleButton("italic","Italic",on:editor.italic) {editor.italic.toggle()}
                    styleButton("underline","Underline",on:editor.underline) {editor.underline.toggle()}
                    styleButton("strikethrough","Strikethrough",on:editor.strike) {editor.strike.toggle()}
                }
                HStack(spacing:12) {
                    styleButton("text.alignleft","Align left",on:editor.alignment == 0) {editor.alignment=0}
                    styleButton("text.aligncenter","Align centre",on:editor.alignment == 1) {editor.alignment=1}
                    styleButton("text.alignright","Align right",on:editor.alignment == 2) {editor.alignment=2}
                }
                if let original=editor.original, !original.ocr, !original.image {
                    Toggle("Keep the PDF's own font when it has the typed letters",isOn:$editor.keepOriginalFont).font(.callout).fixedSize(horizontal:false,vertical:true)
                }
                Text("Click a line on the page and type. Enter applies, Esc cancels. PDF text keeps its own font, size and colour. Text inside images and scans is read with OCR first; its font, size, spacing and colour are detected from the pixels, and the old letters are removed from the image. Fonts come from this Mac. Alignment applies to text boxes and image lines.").font(.caption).foregroundStyle(.secondary).fixedSize(horizontal:false,vertical:true)
                Divider()
                Text("Current Color").font(.headline)
                Button {colorOpen=true} label:{
                    HStack(spacing:10) {
                        ColorGridPicker.swatch(editor.color,size:28)
                        Text(ColorGridPicker.hex(editor.color,alpha:true)).font(.callout.monospaced())
                        Spacer()
                        Image(systemName:"chevron.right").font(.caption).foregroundStyle(.secondary)
                    }.contentShape(Rectangle())
                }.buttonStyle(.plain).fastHelp("Choose a colour").accessibilityLabel("Current colour \(ColorGridPicker.hex(editor.color,alpha:true))")
                .popover(isPresented:$colorOpen,arrowEdge:.leading) {ColorGridPicker(color:$editor.color,saved:$savedColors)}
                Text("Custom Colors").font(.headline)
                LazyVGrid(columns:Array(repeating:GridItem(.fixed(26),spacing:10),count:7),alignment:.leading,spacing:10) {
                    ForEach(Array((Self.swatches+ColorGridPicker.parse(savedColors)).enumerated()),id:\.offset) {_,c in
                        Button {editor.color=c} label:{ColorGridPicker.swatch(c,size:24)}.buttonStyle(.plain).accessibilityLabel("Use colour \(ColorGridPicker.hex(c,alpha:true))")
                    }
                    Button {colorOpen=true} label:{Image(systemName:"plus").font(.caption.weight(.semibold)).frame(width:24,height:24).overlay(Circle().stroke(Color.primary.opacity(0.3),style:StrokeStyle(lineWidth:1,dash:[3])))}
                        .buttonStyle(.plain).fastHelp("Custom colour…").accessibilityLabel("Custom colour")
                }
                Divider()
                HStack(spacing:26) {
                    Button(action:model.undo) {Image(systemName:"arrow.uturn.backward").font(.system(size:20))}.disabled(model.undoStack.isEmpty || model.busy).fastHelp("Undo · ⌘Z").accessibilityLabel("Undo")
                    Button(action:model.redo) {Image(systemName:"arrow.uturn.forward").font(.system(size:20))}.disabled(model.redoStack.isEmpty || model.busy).fastHelp("Redo · ⇧⌘Z").accessibilityLabel("Redo")
                }.buttonStyle(.borderless)
                if editor.tool == .text || editor.tool == .note || editor.selected != nil {
                    Divider()
                    Text(editor.selected == nil ? "New text box / comment":"Selected item").font(.headline)
                    TextField("Text / comment",text:$editor.text)
                    HStack {Button("Apply") {updateAnnotation()}.disabled(editor.selected == nil);Button("Delete",role:.destructive) {deleteAnnotation()}.disabled(editor.selected == nil)}
                }
                if let original=editor.original {
                    Divider()
                    Text(original.image ? "Selected image":original.ocr ? "Selected OCR line":"Selected text object").font(.headline)
                    if !original.ocr {
                        HStack {Text("Move X / Y");TextField("X",value:$editor.offsetX,format:.number);TextField("Y",value:$editor.offsetY,format:.number)}
                        HStack {Text("Scale");Slider(value:$editor.scale,in:0.1...3)}
                        HStack {Text("Rotation");Slider(value:$editor.rotation,in:-180...180)}
                        Button("Apply position / size / rotation") {transformOriginal()}
                        Button("Delete selected content",role:.destructive) {transformOriginal(remove:true)}
                    }
                    if original.image {Button("Replace image…") {insertImage(replace:true)}}
                }
                if let picture=editor.picture, picture.scanned {
                    Divider()
                    Text("Picture in the image").font(.headline)
                    Text("Drag it on the page to move it, or drag a corner to resize it. The space it leaves is filled with the background around it.").font(.caption).foregroundStyle(.secondary).fixedSize(horizontal:false,vertical:true)
                    HStack {
                        Button("Replace…") {replacePicture()}
                        Button("Delete",role:.destructive) {(reader.view as? WizPDFEditView)?.deleteSelectedPicture()}
                    }
                }
                if editTab == .insert {
                    Divider()
                    HStack {Text("Crop image edges");Slider(value:$editor.crop,in:0...0.4)}
                    Text("Crop applies to each edge of the next image you insert or replace.").font(.caption).foregroundStyle(.secondary)
                }
            }.padding(22) }
        }
    }
    /// The main action of the current tool, at the bottom centre: Save (a copy) in Edit, Merge & Organize and Compress;
    /// Export in Convert.
    private var primaryButton:some View {
        let export=tool == .convert
        return Button {if export {runConvert()} else {model.saveAs(history:history)}} label:{
            Label(export ? "Convert":tool == .organize ? "Save PDF":"Save",systemImage:export ? "arrow.triangle.2.circlepath":"square.and.arrow.down")
                .font(.system(size:14,weight:.semibold)).padding(.horizontal,14).frame(height:34)
                .background(Color(red:0.89,green:0.19,blue:0.19),in:Capsule())
        }.buttonStyle(.plain).foregroundStyle(.white).disabled(model.count == 0 || model.busy)
        .fastHelp(export ? "Convert to \(convertTarget.rawValue)":"Save a copy · ⇧⌘S. The original file is not overwritten.").accessibilityLabel(export ? "Convert":"Save")
    }
    @ViewBuilder private var bottomDock:some View {
        if model.count > 0 {
            if tool == .organize {organizeDock}
            else if comparing {dock {primaryButton}}
            else {pageNavigator}
        }
    }
    private func dock<Content:View>(@ViewBuilder _ content:()->Content)->some View {
        HStack(spacing:14) {content()}.font(.system(size:15)).foregroundStyle(.white).buttonStyle(.plain)
            .padding(.horizontal,18).frame(height:50).background(Color.black.opacity(0.8),in:RoundedRectangle(cornerRadius:10)).shadow(color:.black.opacity(0.25),radius:10,y:4)
    }
    /// Merge & Organize: add PDFs, turn or remove the selected pages, split, and save — at the bottom centre.
    private var organizeDock:some View {
        dock {
            Button {model.choose()} label:{Label("Add PDF",systemImage:"plus")}.fastHelp("Add PDFs at the end · ⌘O")
            Rectangle().fill(Color.white.opacity(0.25)).frame(width:1,height:22)
            Text(model.selection.isEmpty ? "\(model.count) pages":"\(model.selection.count) of \(model.count) selected").monospacedDigit().lineLimit(1)
            Button(action:model.rotate) {Image(systemName:"rotate.right")}.fastHelp("Rotate selected pages").disabled(model.selection.isEmpty).accessibilityLabel("Rotate selected pages")
            Button(action:model.delete) {Image(systemName:"trash")}.fastHelp("Delete selected pages").disabled(model.selection.isEmpty || model.selection.count == model.count).accessibilityLabel("Delete selected pages")
            Button {splitOpen=true} label:{Label("Split…",systemImage:"scissors")}.fastHelp("Export pages as separate PDFs")
                .popover(isPresented:$splitOpen) {splitPanel.frame(width:330).fastTooltips()}
            Rectangle().fill(Color.white.opacity(0.25)).frame(width:1,height:22)
            primaryButton
        }.disabled(model.busy)
    }
    /// Re-runs the compression preview a moment after a setting changes.
    private func scheduleCompression() {
        compressWork?.cancel()
        let work=DispatchWorkItem{if tool == .compress && model.count > 0 && !model.busy {model.compress()}}
        compressWork=work;DispatchQueue.main.asyncAfter(deadline:.now()+0.6,execute:work)
    }
    private func compressBinding<T>(_ key:ReferenceWritableKeyPath<PDFWorkspaceModel,T>)->Binding<T> {
        Binding(get:{model[keyPath:key]},set:{model[keyPath:key]=$0;model.compressPreset=3;scheduleCompression()})
    }
    /// Compress panel: presets and the settings that decide size and quality, with the result.
    private var compressionPanel:some View {
        VStack(alignment:.leading,spacing:18) {
            Text("Compression").font(.title3.weight(.semibold))
            Picker("Preset",selection:Binding(get:{model.compressPreset},set:{model.applyCompressPreset($0);scheduleCompression()})) {
                Text("Smallest").tag(0);Text("Balanced").tag(1);Text("High").tag(2);Text("Custom").tag(3)
            }.pickerStyle(.segmented).labelsHidden().accessibilityLabel("Compression preset")
            VStack(alignment:.leading,spacing:6) {
                Text("Image quality").font(.headline)
                HStack {Slider(value:compressBinding(\.compressQuality),in:0.3...0.95,step:0.05).accessibilityLabel("Image quality");Text("\(Int((model.compressQuality*100).rounded()))%").monospacedDigit().frame(width:44,alignment:.trailing)}
            }
            VStack(alignment:.leading,spacing:6) {
                Text("Image resolution").font(.headline)
                Picker("Image resolution",selection:compressBinding(\.compressResolution)) {ForEach([72.0,96,144,200,300],id:\.self) {Text("\(Int($0))").tag($0)}}.pickerStyle(.segmented).labelsHidden()
                Text("dots per inch for photos and scans").font(.caption).foregroundStyle(.secondary)
            }
            if model.compressPreset == 3 {
                Stepper("Largest image side: \(model.compressMaxSide) px",value:compressBinding(\.compressMaxSide),in:600...8000,step:200)
            }
            Divider()
            if model.busy {HStack {ProgressView().controlSize(.small);Text("Compressing…").foregroundStyle(.secondary)}}
            else if let data=model.compressed, model.compressionOriginalBytes > 0 {
                let saved=max(0,1-Double(data.count)/Double(model.compressionOriginalBytes))
                VStack(alignment:.leading,spacing:8) {
                    Text("\(ByteCountFormatter.string(fromByteCount:Int64(model.compressionOriginalBytes),countStyle:.file)) → \(ByteCountFormatter.string(fromByteCount:Int64(data.count),countStyle:.file))").font(.headline).monospacedDigit()
                    ProgressView(value:1-saved).accessibilityLabel("Compressed size")
                    Text(saved > 0.005 ? "\(Int((saved*100).rounded()))% smaller":"Already as small as these settings allow").foregroundStyle(.secondary)
                }
            } else {
                Text("Change a setting or press Preview to see the result.").font(.callout).foregroundStyle(.secondary)
                Button("Preview compression",action:model.compress).disabled(model.count == 0)
            }
            Toggle("Save the compressed version",isOn:$model.showCompressed).disabled(model.compressed == nil)
            Text("Photos and scans are re-encoded as JPEG at this quality and resolution. Text and vector graphics stay sharp. Save writes a copy; the original file is not changed.").font(.caption).foregroundStyle(.secondary).fixedSize(horizontal:false,vertical:true)
            Spacer()
        }.padding(22)
    }
    /// Convert panel: PDF to Word, OpenDocument, RTF, text, web page, Markdown or images; documents and images into PDF.
    private var convertPanel:some View {
        ScrollView { VStack(alignment:.leading,spacing:16) {
            Text("Convert").font(.title3.weight(.semibold))
            if model.count > 0 {
                Text("From this PDF").font(.headline)
                VStack(spacing:4) {
                    ForEach(PDFConvertTarget.allCases) { target in
                        Button {convertTarget=target} label:{
                            HStack(spacing:10) {Image(systemName:target.icon).frame(width:20);Text(target.rawValue);Spacer();if convertTarget == target {Image(systemName:"checkmark").foregroundStyle(preferences.accent)}}
                                .padding(.horizontal,10).frame(height:30).contentShape(Rectangle())
                                .background(convertTarget == target ? preferences.accent.opacity(0.12):Color.clear,in:RoundedRectangle(cornerRadius:6))
                        }.buttonStyle(.plain).accessibilityAddTraits(convertTarget == target ? .isSelected:[])
                    }
                }
                Picker("Pages",selection:$convertSelected) {Text("All pages").tag(false);Text("Selected pages").tag(true)}.pickerStyle(.segmented).labelsHidden().disabled(model.selection.isEmpty)
                if !convertTarget.isImage {Toggle("Read scanned pages with OCR",isOn:$convertOCR)}
                Text(convertTarget.isImage ? "One image per page, saved in a folder you choose." : "The text and its fonts are kept as flowing text; page layout and pictures are not carried over.").font(.caption).foregroundStyle(.secondary).fixedSize(horizontal:false,vertical:true)
                Divider()
            }
            Text("Into PDF").font(.headline)
            Button {importDocument()} label:{Label("Word, RTF, text or web page…",systemImage:"doc.badge.plus")}.disabled(model.busy)
            Button {model.choose(images:true)} label:{Label("Images…",systemImage:"photo.badge.plus")}.disabled(model.busy)
            Text("The new pages are added to this PDF. Use Merge & Organize to arrange them.").font(.caption).foregroundStyle(.secondary).fixedSize(horizontal:false,vertical:true)
        }.padding(22) }
    }
    private func runConvert() {
        guard model.count > 0, !model.busy, let data=try? PDFToolsEngine.data(model.document) else {return}
        let pages=convertSelected && !model.selection.isEmpty ? model.selection.sorted():Array(0..<model.count)
        let target=convertTarget, ocr=convertOCR, base=(model.name as NSString).deletingPathExtension
        let destination:URL
        if target.isImage {
            let panel=NSOpenPanel();panel.canChooseDirectories=true;panel.canChooseFiles=false;panel.canCreateDirectories=true;panel.prompt="Save Here"
            guard panel.runModal() == .OK,let folder=panel.url else{return}
            destination=folder.appendingPathComponent(base)
        } else {
            let panel=NSSavePanel();panel.nameFieldStringValue=base+"."+target.ext;panel.canCreateDirectories=true
            guard panel.runModal() == .OK,let url=panel.url else{return}
            destination=url
        }
        model.busy=true;model.status="Converting to \(target.rawValue)…"
        Task {
            let result=await Task.detached(priority:.userInitiated) {Result {try PDFConvertEngine.export(data,pages:pages,target:target,ocr:ocr,to:destination)}}.value
            model.busy=false
            switch result {
            case .success(let files): model.status="Converted to \(target.rawValue): \(files.count == 1 ? files[0].lastPathComponent:"\(files.count) files")";NSWorkspace.shared.activateFileViewerSelecting(files)
            case .failure(let error): model.error=error.localizedDescription
            }
        }
    }
    private func importDocument() {
        let panel=NSOpenPanel();panel.allowsMultipleSelection=false
        panel.allowedContentTypes=[UTType.rtf,.plainText,.html,UTType(filenameExtension:"docx"),UTType(filenameExtension:"odt"),UTType(filenameExtension:"doc"),UTType(filenameExtension:"rtfd")].compactMap{$0}
        guard panel.runModal() == .OK,let url=panel.url else{return}
        do {
            let pdf=try PDFConvertEngine.pdf(fromDocument:url)
            let out=FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString).appendingPathComponent(url.deletingPathExtension().lastPathComponent+".pdf")
            try FileManager.default.createDirectory(at:out.deletingLastPathComponent(),withIntermediateDirectories:true)
            try pdf.write(to:out);model.add([out]);model.status="\(url.lastPathComponent) was added as PDF pages."
        } catch {model.error=error.localizedDescription}
    }
    private var splitPanel:some View {
        VStack(alignment:.leading,spacing:12) {
            Text("Split into separate PDFs").font(.headline)
            selectionOptions
            Toggle("Split into named groups",isOn:$model.groupedSplit)
            if model.groupedSplit {TextField("1-3, 4-8",text:$model.groupRanges);TextEditor(text:$model.groupNames).frame(height:70);Text("Optional output names, one per line").font(.caption)}
            Button("Export split PDFs") {splitOpen=false;model.action = .split;model.export(policy:preferences.policy,history:history);model.action = .merge}.buttonStyle(StudioPrimaryButton())
        }.padding(18).disabled(model.busy)
    }
    private static let highlightSwatches:[Color]=[Color(red:1,green:0.85,blue:0.2),Color(red:0.55,green:0.9,blue:0.45),Color(red:0.5,green:0.8,blue:1),Color(red:1,green:0.6,blue:0.8),Color(red:1,green:0.7,blue:0.35),Color(red:0.8,green:0.65,blue:1)]
    private var annotateHint:String {
        switch editor.tool {
        case .highlight: return "Drag across text to mark it. On scanned pages without text, drag over the area to mark."
        case .note: return "Click where the comment goes, then type it below."
        case .rectangle,.ellipse,.arrow: return "Drag on the page to draw the shape. Use Select to move or resize it."
        case .pen: return "Draw with the mouse or trackpad. Each stroke is kept."
        default: return "Click a mark to select it. Shapes, drawings and comments can be dragged; highlights stay on their text. Press Delete to remove the selection."
        }
    }
    private func markKind(_ a:PDFAnnotation)->String {
        switch a.type ?? "" {case "Highlight":return "Highlight";case "Underline":return "Underline";case "StrikeOut":return "Strikethrough";case "Text":return "Comment";case "Square":return "Rectangle";case "Circle":return "Ellipse";case "Line":return "Arrow";case "Ink":return "Drawing";case "FreeText":return "Text box";default:return "Annotation"}
    }
    /// Changes the selected mark, with one undo step per selection.
    private func editSelected(_ change:(PDFAnnotation)->Void) {
        guard let a=editor.selected else{return}
        do {
            if styledAnnotation != ObjectIdentifier(a) {try model.checkpoint();styledAnnotation=ObjectIdentifier(a)}
            change(a);model.changed();reader.view?.needsDisplay=true
        } catch {model.error=error.localizedDescription}
    }
    private var markColorBinding:Binding<Color> {
        Binding(get:{editor.annotationColor},set:{c in
            editor.annotationColor=c
            if let a=editor.selected,!PDFEditState.isTextMark(a),a.type != "FreeText" {editSelected{$0.color=NSColor(c)}}
        })
    }
    private var lineWidthBinding:Binding<Double> {
        Binding(get:{editor.lineWidth},set:{w in
            editor.lineWidth=w
            if let a=editor.selected,["Square","Circle","Line","Ink"].contains(a.type ?? "") {editSelected{let border=PDFBorder();border.lineWidth=CGFloat(w);$0.border=border}}
        })
    }
    private var commentBinding:Binding<String> {
        Binding(get:{editor.selected?.contents ?? ""},set:{text in
            guard let a=editor.selected else{return}
            if styledAnnotation != ObjectIdentifier(a) {do{try model.checkpoint();styledAnnotation=ObjectIdentifier(a)}catch{model.error=error.localizedDescription;return}}
            a.contents=text
            // Saved after a short pause, so typing stays smooth.
            commentWork?.cancel();let work=DispatchWorkItem{model.changed()};commentWork=work
            DispatchQueue.main.asyncAfter(deadline:.now()+0.6,execute:work)
        })
    }
    private func setHighlightColor(_ c:Color) {
        editor.highlightColor=c
        if let a=editor.selected,PDFEditState.isTextMark(a) {editSelected{$0.color=NSColor(c)}}
    }
    /// Annotate panel: only what marking up needs (colour, line width, comment text, delete).
    private var annotationPanel:some View {
        let marking=editor.tool == .highlight || PDFEditState.isTextMark(editor.selected)
        let lines=[PDFEditTool.rectangle,.ellipse,.arrow,.pen].contains(editor.tool) || ["Square","Circle","Line","Ink"].contains(editor.selected?.type ?? "")
        return VStack(spacing:0) {
            ScrollView { VStack(alignment:.leading,spacing:18) {
                Text("Annotate").font(.title3.weight(.semibold))
                Text(annotateHint).font(.caption).foregroundStyle(.secondary).fixedSize(horizontal:false,vertical:true)
                if let a=editor.selected {Label("Selected: \(markKind(a))",systemImage:"checkmark.circle").font(.callout.weight(.medium))}
                if marking {
                    if editor.selected == nil {
                        Picker("Mark",selection:$editor.markStyle) {Text("Highlight").tag(0);Text("Underline").tag(1);Text("Strikethrough").tag(2)}.pickerStyle(.segmented).labelsHidden().accessibilityLabel("Mark style")
                            .fastHelp("Highlight \(PDFAnnotateShortcut.label(.highlight,style:0) ?? "") · Underline \(PDFAnnotateShortcut.label(.highlight,style:1) ?? "") · Strikethrough \(PDFAnnotateShortcut.label(.highlight,style:2) ?? "")")
                    }
                    Text("Colour").font(.headline)
                    HStack(spacing:10) {
                        ForEach(Array(Self.highlightSwatches.enumerated()),id:\.offset) {_,c in
                            Button {setHighlightColor(c)} label:{ColorGridPicker.swatch(c,size:26)}.buttonStyle(.plain).accessibilityLabel("Mark colour \(ColorGridPicker.hex(c))")
                        }
                    }
                } else {
                    Text("Colour").font(.headline)
                    LazyVGrid(columns:Array(repeating:GridItem(.fixed(26),spacing:10),count:7),alignment:.leading,spacing:10) {
                        ForEach(Array((Self.swatches+ColorGridPicker.parse(savedColors)).enumerated()),id:\.offset) {_,c in
                            Button {markColorBinding.wrappedValue=c} label:{ColorGridPicker.swatch(c,size:24)}.buttonStyle(.plain).accessibilityLabel("Use colour \(ColorGridPicker.hex(c,alpha:true))")
                        }
                        Button {markColorOpen=true} label:{Image(systemName:"plus").font(.caption.weight(.semibold)).frame(width:24,height:24).overlay(Circle().stroke(Color.primary.opacity(0.3),style:StrokeStyle(lineWidth:1,dash:[3])))}
                            .buttonStyle(.plain).fastHelp("Custom colour…").accessibilityLabel("Custom colour")
                            .popover(isPresented:$markColorOpen,arrowEdge:.leading) {ColorGridPicker(color:markColorBinding,saved:$savedColors)}
                    }
                    if lines {
                        Text("Line width").font(.headline)
                        HStack {
                            Slider(value:lineWidthBinding,in:1...12,step:0.5).accessibilityLabel("Line width")
                            Text("\(editor.lineWidth.formatted(.number.precision(.fractionLength(0...1)))) pt").monospacedDigit().frame(width:48,alignment:.trailing)
                        }
                    }
                }
                if editor.selected?.type == "Text" {
                    Text("Comment").font(.headline)
                    TextEditor(text:commentBinding).font(.body).frame(minHeight:110).padding(4)
                        .overlay(RoundedRectangle(cornerRadius:6).stroke(Color.primary.opacity(0.18))).accessibilityLabel("Comment text")
                }
                if editor.selected != nil {Button("Delete selected mark",role:.destructive) {deleteAnnotation()}}
                Divider()
                HStack(spacing:26) {
                    Button(action:model.undo) {Image(systemName:"arrow.uturn.backward").font(.system(size:20))}.disabled(model.undoStack.isEmpty || model.busy).fastHelp("Undo · ⌘Z").accessibilityLabel("Undo")
                    Button(action:model.redo) {Image(systemName:"arrow.uturn.forward").font(.system(size:20))}.disabled(model.redoStack.isEmpty || model.busy).fastHelp("Redo · ⇧⌘Z").accessibilityLabel("Redo")
                }.buttonStyle(.borderless)
            }.padding(22) }
        }
    }
    private var stampPanel:some View {
        ScrollView {VStack(alignment:.leading,spacing:12) {
            Text("Palang IC").font(.headline)
            TextField("Purpose",text:$stamp.purpose);TextField("Recipient / organization",text:$stamp.recipient);TextField("Date (optional)",text:$stamp.date)
            HStack {Text("Horizontal");Slider(value:$stamp.x,in:0.1...0.9)}
            HStack {Text("Vertical");Slider(value:$stamp.y,in:0.1...0.9)}
            HStack {Text("Angle");Slider(value:$stamp.angle,in:-80...80)}
            HStack {Text("Size");Slider(value:$stamp.size,in:8...48)}
            HStack {Text("Opacity");Slider(value:$stamp.opacity,in:0.15...1);ColorPicker("Color",selection:$stampColor).labelsHidden()}
            Toggle("Flatten to page image",isOn:$stamp.flatten)
            Text("Applies to selected pages, or all pages if none are selected. Flattening removes selectable text on those pages. It does not make a watermark impossible to remove.").font(.caption).foregroundStyle(.secondary)
            Button("Preview") {previewStamp()}.disabled(model.count == 0 || stamp.text.isEmpty)
            if let preview=stampPreview,let page=preview.page(at:model.indices.first ?? 0) {Image(nsImage:page.thumbnail(of:NSSize(width:450,height:520),for:.mediaBox)).resizable().scaledToFit().frame(height:220)}
            Button("Apply watermark") {if let result=stampPreview {model.replaceWithEdit(result,message:"Palang IC applied. Save As to export a new copy.");stampOpen=false}}.disabled(stampPreview == nil)
        }.padding(18)}
        .onChange(of:stamp.purpose){_,_ in stampPreview=nil}.onChange(of:stamp.recipient){_,_ in stampPreview=nil}.onChange(of:stamp.date){_,_ in stampPreview=nil}
        .onChange(of:stamp.x){_,_ in stampPreview=nil}.onChange(of:stamp.y){_,_ in stampPreview=nil}.onChange(of:stamp.angle){_,_ in stampPreview=nil}.onChange(of:stamp.size){_,_ in stampPreview=nil}.onChange(of:stamp.opacity){_,_ in stampPreview=nil}.onChange(of:stamp.flatten){_,_ in stampPreview=nil}.onChange(of:stampColor){_,_ in stampPreview=nil}
    }
    private func requestClose() {
        guard !model.busy else {return}
        if model.hasUnsavedChanges {confirmClose=true} else {finishClose(.discard)}
    }
    private func finishClose(_ choice:PDFWorkspaceModel.CloseChoice) {
        if model.closeDocument(choice) {select(.edit);search="";stampPreview=nil;editor.original=nil;editor.selected=nil}
    }
    private func saveAndClose() {
        if model.closeDocument(.save,save:{model.saveAs(history:history)}) {
            select(.edit);search="";stampPreview=nil;editor.original=nil;editor.selected=nil
        }
    }
    private func applyOriginalText() {
        guard let object=editor.original else{return}
        model.error=nil
        do {let result=try PDFNativeEngine.replaceText(model.document,object:object,state:editor);model.replaceWithEdit(result,message:"Original text replaced. Check the layout, then Save As.")}catch{model.error=error.localizedDescription}
    }
    private func transformOriginal(remove:Bool=false) {
        guard let object=editor.original else{return}
        do {let result=try PDFNativeEngine.transform(model.document,object:object,x:editor.offsetX,y:editor.offsetY,scale:editor.scale,degrees:editor.rotation,remove:remove);model.replaceWithEdit(result,message:remove ? "Content object deleted. This is not secure redaction.":"Content object updated. Save As to keep the result.")}catch{model.error=error.localizedDescription}
    }
    private func insertImage(replace:Bool) {
        guard model.count>0 else{return}
        let panel=NSOpenPanel();panel.allowedContentTypes=ConverterEngine.readableTypes
        guard panel.runModal() == .OK,let url=panel.url else{return}
        do {
            var image=try ConverterEngine.decode(url,edge:2400)
            if editor.crop>0 {let margin=editor.crop;guard let cropped=image.cropping(to:CGRect(x:Double(image.width)*margin,y:Double(image.height)*margin,width:Double(image.width)*(1-2*margin),height:Double(image.height)*(1-2*margin))) else{throw CompressionEngine.failure("Cannot crop image.")};image=cropped}
            let page=replace ? editor.original?.page ?? 0 : max(0,reader.page-1)
            let result=try PDFNativeEngine.insertImage(model.document,page:page,replacing:replace ? editor.original?.index ?? -1:-1,image:image)
            model.replaceWithEdit(result,message:"Image inserted. Use Edit Content to move, resize or rotate it.")
        }catch{model.error=error.localizedDescription}
    }
    private func redact() {
        guard let selection=reader.view?.currentSelection,!selection.pages.isEmpty else{model.error="Select the text to redact first.";return}
        do {
            let areas=selection.pages.map{(model.document.index(for:$0),selection.bounds(for:$0))}
            let result=try PDFEditEngine.redact(model.document,areas:areas)
            model.replaceWithEdit(result,message:"Selected content redacted. All pages are now images. Save As to export.")
        }catch{model.error=error.localizedDescription}
    }
    private func previewStamp() { do {stamp.color=NSColor(stampColor);stampPreview=try PDFEditEngine.stamp(model.document,indices:model.indices,settings:stamp)} catch {model.error=error.localizedDescription} }
    private func replacePicture() {
        let panel=NSOpenPanel();panel.allowedContentTypes=ConverterEngine.readableTypes
        guard panel.runModal() == .OK,let url=panel.url else{return}
        do {let image=try ConverterEngine.decode(url,edge:2400);(reader.view as? WizPDFEditView)?.replaceSelectedPicture(with:image)} catch {model.error=error.localizedDescription}
    }
    private func updateAnnotation() {guard let a=editor.selected else{return};do{try model.checkpoint();editor.style(a);if a.type == "Text" {a.contents=editor.text};model.changed()}catch{model.error=error.localizedDescription}}
    private func deleteAnnotation() {guard let a=editor.selected,let page=a.page else{return};do{try model.checkpoint();page.removeAnnotation(a);model.changed()}catch{model.error=error.localizedDescription}}
    private func ocr() {
        guard let page=reader.view?.currentPage ?? model.document.page(at:model.indices.first ?? 0),let data=page.dataRepresentation else{return}
        model.busy=true
        Task {defer{model.busy=false};do{editor.ocrText=try await Task.detached {guard let doc=PDFDocument(data:data),let p=doc.page(at:0) else{throw CompressionEngine.failure("Cannot read page.")};return try withExtendedLifetime(doc) {try PDFEditEngine.recognize(p)}}.value;ocrOpen=true}catch{model.error=error.localizedDescription}}
    }
    private func pageCard(_ i:Int,large:Bool)->some View {
        VStack(spacing:7) {
            if let page=model.document.page(at:i) {Image(nsImage:PDFThumbnailCache.shared.image(page,size:NSSize(width:large ? 240:160,height:large ? 300:200),version:model.revision)).resizable().scaledToFit().frame(height:large ? 160:115)}
            Text("\(i+1)").font(.caption.monospacedDigit())
        }.padding(8).frame(maxWidth:.infinity).background(model.selection.contains(i) ? preferences.accent.opacity(0.16):Color.primary.opacity(0.04),in:RoundedRectangle(cornerRadius:8))
        .overlay(RoundedRectangle(cornerRadius:8).stroke(model.selection.contains(i) ? preferences.accent:.clear,lineWidth:2))
        .contentShape(Rectangle()).onTapGesture {if NSEvent.modifierFlags.contains(.command) {if model.selection.contains(i){model.selection.remove(i)}else{model.selection.insert(i)}}else{model.selection=[i]};if comparing{comparison.go(to:i)}else{reader.go(to:i+1)}}
        .draggable("wizlab-page:\(i)").dropDestination(for:String.self){values,_ in movePage(values,to:i)}.disabled(model.busy).accessibilityLabel("Page \(i+1)")
    }
    private func movePage(_ values:[String],to:Int)->Bool {guard let v=values.first,v.hasPrefix("wizlab-page:"),let from=Int(v.dropFirst(12)) else{return false};withAnimation(reduceMotion ? nil:.easeInOut(duration:0.2)){model.move(from,before:to)};return true}
    private func select(_ item:PDFWorkspaceTool) {if item == .edit {editor.tool = .select;editTab = .annotate};tool=item;model.organize=item == .organize;model.showCompressed=item == .compress && model.compressed != nil;switch item{case .edit,.organize:model.action = .merge;case .compress:model.action = .compress;case .convert:model.action = .toImages};if item == .compress && model.count > 0 && model.compressed == nil{model.compress()}}
    private func setZoom(_ value:Double) {zoom=min(4,max(0.1,value));if comparing {let previous=comparison.before?.scaleFactor ?? 1;comparison.zoom(zoom/max(previous,0.001))}else{reader.view?.autoScales=false;reader.view?.scaleFactor=zoom;reader.refresh()}}
    private func fit(){if comparing{comparison.fit();zoom=Double(comparison.before?.scaleFactor ?? 1)}else{reader.fit();zoom=Double(reader.view?.scaleFactor ?? 1)}}
    private func find(){guard !search.isEmpty else{return};let found=model.document.findString(search,withOptions:[.caseInsensitive]);if matches.first?.string != found.first?.string || matches.count != found.count{matchIndex=0};matches=found;guard !matches.isEmpty else{model.status="No text matches.";return};if tool != .edit {select(.edit)};reader.view?.highlightedSelections=matches;reader.view?.go(to:matches[matchIndex % matches.count]);matchIndex += 1}
    private func route(){if state.selected.hasPrefix("pdf:"),let action=PDFAction(rawValue:String(state.selected.dropFirst(4))){select(action == .compress ? .compress:(action == .split || action == .merge) ? .organize:.convert);if action == .split {model.action = .split}}else if model.organize{select(.organize)};if let replay=state.pendingPDFReplay{state.pendingPDFReplay=nil;model.add((replay.inputs ?? [replay.input]).map{URL(fileURLWithPath:$0)})};if !state.pendingPDFInputs.isEmpty{let urls=state.pendingPDFInputs;state.pendingPDFInputs=[];model.add(urls)}}
    private let shortcutRows:[(String,String,String)]=[("doc.badge.plus","New document","⌘N"),("folder","Open PDF","⌘O"),("square.and.arrow.down","Save As","⇧⌘S"),("arrow.uturn.backward","Undo / Redo","⌘Z / ⇧⌘Z"),("magnifyingglass","Find text","⌘F"),("plus.magnifyingglass","Zoom in / out","⌘+ / ⌘−"),("arrow.up.left.and.arrow.down.right","Actual size / Fit","⌘0 / ⇧⌘0"),("sidebar.right","Thumbnails","⌥⌘T"),("arrow.up.left.and.arrow.down.right","Focus Mode","⇧⌘F"),("square.and.pencil","Edit / Merge & Organize","⌘1 / ⌘2"),("arrow.triangle.2.circlepath","Compress / Convert","⌘4 / ⌘5"),("keyboard","Shortcuts","⌘/"),("xmark","Dismiss","Esc")]
    private func shortcutRow(_ icon:String,_ title:String,_ keys:String)->some View {HStack{Image(systemName:icon).frame(width:24);Text(title);Spacer();Text(keys).foregroundStyle(.secondary).monospacedDigit()}}
    private var shortcutSheet:some View {
        ScrollView {VStack(alignment:.leading,spacing:13){
            Text("PDF Shortcuts").font(.headline)
            ForEach(shortcutRows,id:\.1){row in shortcutRow(row.0,row.1,row.2)}
            Divider()
            Text("Annotate").font(.headline)
            ForEach(PDFAnnotateShortcut.all,id:\.key){entry in shortcutRow(entry.icon,entry.title,entry.label)}
            shortcutRow("delete.left","Delete selected mark","⌫")
        }.padding(22)}.frame(width:430,height:600)
    }
    private var shortcutBindings:some View {
        Group {
            Button("New PDF"){confirmClear=true}.keyboardShortcut("n")
            Button("Save PDF"){model.saveAs(history:history)}.keyboardShortcut("s",modifiers:[.command,.shift])
            Button("Undo PDF",action:model.undo).keyboardShortcut("z")
            Button("Redo PDF",action:model.redo).keyboardShortcut("z",modifiers:[.command,.shift])
            Button("Find PDF"){searchOpen=true}.keyboardShortcut("f")
            Button("Zoom in"){setZoom(zoom*1.2)}.keyboardShortcut("+")
            Button("Zoom out"){setZoom(zoom/1.2)}.keyboardShortcut("-")
            Button("Actual size"){setZoom(1)}.keyboardShortcut("0")
            Button("Fit",action:fit).keyboardShortcut("0",modifiers:[.command,.shift])
            Button("Thumbnails"){showPages.toggle()}.keyboardShortcut("t",modifiers:[.command,.option])
            Button("Focus"){state.pdfFocus.toggle()}.keyboardShortcut("f",modifiers:[.command,.shift])
            Button("Shortcuts"){shortcutsOpen.toggle()}.keyboardShortcut("/")
            Button("Edit"){select(.edit)}.keyboardShortcut("1")
            Button("Merge"){select(.organize)}.keyboardShortcut("2")
            Button("Organize"){select(.organize)}.keyboardShortcut("3")
            Button("Compress"){select(.compress)}.keyboardShortcut("4")
            Button("Convert"){select(.convert)}.keyboardShortcut("5")
            ForEach(PDFAnnotateShortcut.all,id:\.key) { entry in
                Button(entry.title){useAnnotateTool(entry)}.keyboardShortcut(KeyEquivalent(entry.key),modifiers:[.control,.command])
            }
        }.disabled(model.busy)
    }
}

private struct PDFToolbarButton: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.frame(minWidth:40,minHeight:40).contentShape(Rectangle())
            .background(configuration.isPressed ? Color.primary.opacity(0.10) : .clear,in:RoundedRectangle(cornerRadius:8))
    }
}

/// Colour picker in the style of design tools: palette grid, opacity, Hex or RGB entry, and saved colours.
struct ColorGridPicker: View {
    @Binding var color: Color
    /// Saved colours, comma-separated #RRGGBBAA values.
    @Binding var saved: String
    @State private var format = 0
    @State private var hexText = ""
    @State private var rgbText = ["0", "0", "0"]
    @State private var opacityText = "100"

    static let hues: [Double] = [80, 110, 145, 170, 190, 205, 220, 235, 248, 262, 275, 290, 320, 340, 355, 15, 32, 48]
    static let lightness: [Double] = [0.96, 0.91, 0.84, 0.76, 0.67, 0.58, 0.49, 0.41, 0.33, 0.25, 0.16]

    static func rgba(_ color: Color) -> (Double, Double, Double, Double) {
        let c = NSColor(color).usingColorSpace(.sRGB) ?? .black
        return (Double(c.redComponent), Double(c.greenComponent), Double(c.blueComponent), Double(c.alphaComponent))
    }
    static func hsl(_ h: Double, _ s: Double, _ l: Double) -> Color {
        let c = (1 - abs(2 * l - 1)) * s, hp = h / 60, x = c * (1 - abs(hp.truncatingRemainder(dividingBy: 2) - 1)), m = l - c / 2
        let rgb: (Double, Double, Double) = hp < 1 ? (c, x, 0) : hp < 2 ? (x, c, 0) : hp < 3 ? (0, c, x) : hp < 4 ? (0, x, c) : hp < 5 ? (x, 0, c) : (c, 0, x)
        return Color(.sRGB, red: rgb.0 + m, green: rgb.1 + m, blue: rgb.2 + m, opacity: 1)
    }
    static func hex(_ color: Color, alpha: Bool = false) -> String {
        let (r, g, b, a) = rgba(color)
        let base = String(format: "#%02X%02X%02X", Int((r * 255).rounded()), Int((g * 255).rounded()), Int((b * 255).rounded()))
        return alpha && a < 0.995 ? base + " · \(Int((a * 100).rounded()))%" : base
    }
    static func color(hex text: String) -> Color? {
        var s = text.trimmingCharacters(in: .whitespaces).uppercased()
        if s.hasPrefix("#") { s.removeFirst() }
        guard s.count == 6 || s.count == 8, let v = UInt64(s, radix: 16) else { return nil }
        if s.count == 8 { return Color(.sRGB, red: Double((v >> 24) & 255) / 255, green: Double((v >> 16) & 255) / 255, blue: Double((v >> 8) & 255) / 255, opacity: Double(v & 255) / 255) }
        return Color(.sRGB, red: Double((v >> 16) & 255) / 255, green: Double((v >> 8) & 255) / 255, blue: Double(v & 255) / 255, opacity: 1)
    }
    static func parse(_ saved: String) -> [Color] { saved.split(separator: ",").compactMap { color(hex: String($0)) } }
    static func storeValue(_ color: Color) -> String {
        let (r, g, b, a) = rgba(color)
        return String(format: "#%02X%02X%02X%02X", Int((r * 255).rounded()), Int((g * 255).rounded()), Int((b * 255).rounded()), Int((a * 255).rounded()))
    }
    static func matches(_ a: Color, _ b: (Double, Double, Double, Double)) -> Bool {
        let x = rgba(a)
        return abs(x.0 - b.0) < 0.01 && abs(x.1 - b.1) < 0.01 && abs(x.2 - b.2) < 0.01
    }
    static func swatch(_ color: Color, size: CGFloat) -> some View {
        ZStack { Checkerboard().clipShape(Circle()); Circle().fill(color) }
            .frame(width: size, height: size).overlay(Circle().stroke(Color.primary.opacity(0.2)))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            palette
            grays
            Text("Opacity").font(.headline)
            OpacityTrack(color: color, opacity: Binding(get: { Self.rgba(color).3 }, set: { setAlpha($0) }))
            HStack(spacing: 8) {
                Picker("Format", selection: $format) { Text("Hex").tag(0); Text("RGB").tag(1) }.labelsHidden().frame(width: 78)
                HStack(spacing: 6) {
                    Self.swatch(color, size: 18)
                    if format == 0 {
                        TextField("#000000", text: $hexText).textFieldStyle(.plain).font(.body.monospaced()).onSubmit(applyHex).accessibilityLabel("Hex colour")
                    } else {
                        ForEach(0..<3, id: \.self) { i in
                            TextField(["R", "G", "B"][i], text: $rgbText[i]).textFieldStyle(.plain).frame(width: 32).onSubmit(applyRGB).accessibilityLabel(["Red", "Green", "Blue"][i])
                        }
                    }
                    Spacer(minLength: 0)
                    Divider().frame(height: 18)
                    TextField("100", text: $opacityText).textFieldStyle(.plain).frame(width: 32).multilineTextAlignment(.trailing).onSubmit(applyOpacity).accessibilityLabel("Opacity percent")
                    Text("%").foregroundStyle(.secondary)
                }
                .padding(.horizontal, 10).frame(height: 32)
                .overlay(RoundedRectangle(cornerRadius: 8).stroke(Color.primary.opacity(0.18)))
            }
            HStack {
                Text("Saved").font(.headline)
                Spacer()
                Button(action: addSaved) { Label("Add", systemImage: "plus") }.buttonStyle(.borderless).fastHelp("Save the current colour")
            }
            let savedColors = Self.parse(saved)
            if savedColors.isEmpty {
                Text("Colours you add appear here.").font(.caption).foregroundStyle(.secondary)
            } else {
                let current = Self.rgba(color)
                LazyVGrid(columns: Array(repeating: GridItem(.fixed(28), spacing: 8), count: 9), alignment: .leading, spacing: 8) {
                    ForEach(Array(savedColors.enumerated()), id: \.offset) { index, c in
                        Button { color = c } label: {
                            Self.swatch(c, size: 26).padding(2)
                                .overlay(Circle().stroke(Self.matches(c, current) && abs(Self.rgba(c).3 - current.3) < 0.01 ? Color.accentColor : .clear, lineWidth: 2))
                        }.buttonStyle(.plain).accessibilityLabel("Saved colour \(Self.hex(c, alpha: true))")
                        .contextMenu { Button("Remove", role: .destructive) { removeSaved(index) } }
                    }
                }
            }
        }
        .padding(18).frame(width: 360)
        .onAppear(perform: syncFields)
        .onChange(of: Self.storeValue(color)) { _, _ in syncFields() }
    }

    private var palette: some View {
        let current = Self.rgba(color)
        return VStack(spacing: 0) {
            ForEach(Self.lightness.indices, id: \.self) { row in
                HStack(spacing: 0) {
                    ForEach(Self.hues.indices, id: \.self) { column in
                        let cell = Self.hsl(Self.hues[column], 0.72, Self.lightness[row])
                        Rectangle().fill(cell).frame(height: 18)
                            .overlay(Self.matches(cell, current) ? RoundedRectangle(cornerRadius: 2).stroke(Color.white, lineWidth: 2.5).padding(1.5).shadow(color: .black.opacity(0.35), radius: 1.5) : nil)
                            .contentShape(Rectangle()).onTapGesture { pick(cell) }
                    }
                }
            }
        }
        .clipShape(RoundedRectangle(cornerRadius: 10))
        .accessibilityElement(children: .ignore).accessibilityLabel("Colour palette")
    }
    private var grays: some View {
        let current = Self.rgba(color)
        return HStack(spacing: 0) {
            ForEach(0..<12, id: \.self) { i in
                let v = 1 - Double(i) / 11
                let cell = Color(.sRGB, red: v, green: v, blue: v, opacity: 1)
                Rectangle().fill(cell).frame(height: 18)
                    .overlay(Self.matches(cell, current) ? RoundedRectangle(cornerRadius: 2).stroke(i < 6 ? Color.accentColor : .white, lineWidth: 2.5).padding(1.5) : nil)
                    .contentShape(Rectangle()).onTapGesture { pick(cell) }
            }
        }
        .clipShape(RoundedRectangle(cornerRadius: 6)).overlay(RoundedRectangle(cornerRadius: 6).stroke(Color.primary.opacity(0.12)))
        .accessibilityElement(children: .ignore).accessibilityLabel("Greys")
    }

    private func syncFields() {
        let (r, g, b, a) = Self.rgba(color)
        hexText = Self.hex(color)
        rgbText = [r, g, b].map { String(Int(($0 * 255).rounded())) }
        opacityText = String(Int((a * 100).rounded()))
    }
    private func setAlpha(_ alpha: Double) {
        let (r, g, b, _) = Self.rgba(color)
        color = Color(.sRGB, red: r, green: g, blue: b, opacity: max(0, min(1, alpha)))
    }
    /// Takes the hue of `cell` and keeps the current opacity.
    private func pick(_ cell: Color) {
        let alpha = Self.rgba(color).3, (r, g, b, _) = Self.rgba(cell)
        color = Color(.sRGB, red: r, green: g, blue: b, opacity: alpha)
    }
    private func applyHex() {
        guard let parsed = Self.color(hex: hexText) else { syncFields(); return }
        let digits = hexText.filter { $0.isHexDigit }.count
        if digits == 8 { color = parsed } else { pick(parsed) }
    }
    private func applyRGB() {
        let values = rgbText.compactMap { Double($0.trimmingCharacters(in: .whitespaces)) }
        guard values.count == 3 else { syncFields(); return }
        let alpha = Self.rgba(color).3
        color = Color(.sRGB, red: max(0, min(255, values[0])) / 255, green: max(0, min(255, values[1])) / 255, blue: max(0, min(255, values[2])) / 255, opacity: alpha)
    }
    private func applyOpacity() {
        guard let percent = Double(opacityText.replacingOccurrences(of: "%", with: "").trimmingCharacters(in: .whitespaces)) else { syncFields(); return }
        setAlpha(max(0, min(100, percent)) / 100)
    }
    private func addSaved() {
        var list = saved.split(separator: ",").map(String.init)
        let value = Self.storeValue(color)
        list.removeAll { $0 == value }
        list.insert(value, at: 0)
        saved = list.prefix(27).joined(separator: ",")
    }
    private func removeSaved(_ index: Int) {
        var list = saved.split(separator: ",").map(String.init)
        guard index < list.count else { return }
        list.remove(at: index)
        saved = list.joined(separator: ",")
    }
}

/// Opacity slider over a checkerboard, from transparent to the opaque colour.
struct OpacityTrack: View {
    let color: Color
    @Binding var opacity: Double
    var body: some View {
        let (r, g, b, _) = ColorGridPicker.rgba(color)
        let solid = Color(.sRGB, red: r, green: g, blue: b, opacity: 1)
        GeometryReader { geometry in
            let width = geometry.size.width
            ZStack(alignment: .leading) {
                Checkerboard().clipShape(Capsule())
                LinearGradient(colors: [solid.opacity(0), solid], startPoint: .leading, endPoint: .trailing).clipShape(Capsule())
                Circle().fill(solid).frame(width: 22, height: 22).overlay(Circle().stroke(Color.white, lineWidth: 3)).shadow(color: .black.opacity(0.3), radius: 1.5)
                    .offset(x: max(0, min(width - 22, opacity * (width - 22))))
            }
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0).onChanged { value in opacity = max(0, min(1, (value.location.x - 11) / max(1, width - 22))) })
        }
        .frame(height: 22)
        .accessibilityElement().accessibilityLabel("Opacity").accessibilityValue("\(Int((opacity * 100).rounded())) percent")
        .accessibilityAdjustableAction { direction in opacity = max(0, min(1, opacity + (direction == .increment ? 0.05 : -0.05))) }
    }
}

struct Checkerboard: View {
    var body: some View {
        Canvas { context, size in
            let s: CGFloat = 5
            for y in stride(from: CGFloat(0), to: size.height, by: s) {
                for x in stride(from: CGFloat(0), to: size.width, by: s) where (Int(x / s) + Int(y / s)) % 2 == 0 {
                    context.fill(Path(CGRect(x: x, y: y, width: s, height: s)), with: .color(Color.gray.opacity(0.3)))
                }
            }
        }
        .background(Color.white)
    }
}
