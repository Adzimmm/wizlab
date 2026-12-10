import SwiftUI
import AppKit
import PDFKit
import UniformTypeIdentifiers

struct PDFDropZone: View {
    let acceptsImages: Bool
    let choose: () -> Void
    let add: ([URL]) -> Void
    var body: some View {
        StudioDropArea(title: acceptsImages ? "Drop images here" : "Drop PDFs here",
                       detail: "Choose files from your Mac or drag them into this area.",
                       symbol: acceptsImages ? "photo.on.rectangle.angled" : "doc.badge.plus",
                       choose: choose, add: add)
    }
}

@MainActor final class PDFReaderState: ObservableObject {
    @Published private(set) var page = 0
    @Published private(set) var pageCount = 0
    @Published private(set) var zoom = "Fit"
    weak var view: PDFView?

    func attach(_ pdfView: PDFView) {
        view = pdfView
        refresh()
    }
    func refresh() {
        guard let view else { page = 0; pageCount = 0; zoom = "Fit"; return }
        pageCount = view.document?.pageCount ?? 0
        if let current = view.currentPage, let index = view.document?.index(for: current) { page = index + 1 }
        else { page = pageCount > 0 ? 1 : 0 }
        zoom = view.autoScales ? "Fit" : "\(Int((view.scaleFactor * 100).rounded()))%"
    }
    func previous() { go(to: page - 1) }
    func next() { go(to: page + 1) }
    func go(to number: Int) {
        guard let view, let page = view.document?.page(at: number - 1) else { return }
        view.go(to: page)
        refresh()
    }
    func zoomIn() { changeZoom(1.2) }
    func zoomOut() { changeZoom(1 / 1.2) }
    private func changeZoom(_ multiplier: CGFloat) {
        guard let view else { return }
        let current = view.scaleFactor
        view.autoScales = false
        view.scaleFactor = min(max(current * multiplier, view.minScaleFactor), view.maxScaleFactor)
        refresh()
    }
    func fit() { view?.autoScales = true; refresh() }
}

private final class PDFReaderHost: NSView {
    let pdfView = PDFView()
    let thumbnails = PDFThumbnailView()
    var loadedURL: URL?

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        wantsLayer = true
        layer?.cornerRadius = 12
        layer?.masksToBounds = true
        pdfView.autoScales = true
        pdfView.displayMode = .singlePageContinuous
        pdfView.displayDirection = .vertical
        pdfView.displaysPageBreaks = true
        pdfView.backgroundColor = .windowBackgroundColor
        thumbnails.pdfView = pdfView
        thumbnails.thumbnailSize = NSSize(width: 104, height: 136)
        thumbnails.backgroundColor = .controlBackgroundColor
        addSubview(thumbnails)
        addSubview(pdfView)
        thumbnails.translatesAutoresizingMaskIntoConstraints = false
        pdfView.translatesAutoresizingMaskIntoConstraints = false
        NSLayoutConstraint.activate([
            thumbnails.leadingAnchor.constraint(equalTo: leadingAnchor),
            thumbnails.topAnchor.constraint(equalTo: topAnchor),
            thumbnails.bottomAnchor.constraint(equalTo: bottomAnchor),
            thumbnails.widthAnchor.constraint(equalToConstant: 146),
            pdfView.leadingAnchor.constraint(equalTo: thumbnails.trailingAnchor, constant: 1),
            pdfView.topAnchor.constraint(equalTo: topAnchor),
            pdfView.trailingAnchor.constraint(equalTo: trailingAnchor),
            pdfView.bottomAnchor.constraint(equalTo: bottomAnchor)
        ])
    }
    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }
}

private struct PDFReaderCanvas: NSViewRepresentable {
    let url: URL
    @ObservedObject var reader: PDFReaderState

    func makeCoordinator() -> Coordinator { Coordinator(reader: reader) }
    func makeNSView(context: Context) -> PDFReaderHost {
        let host = PDFReaderHost(frame: .zero)
        context.coordinator.observe(host.pdfView)
        load(url, into: host)
        return host
    }
    func updateNSView(_ host: PDFReaderHost, context: Context) {
        if host.loadedURL != url { load(url, into: host) }
    }
    private func load(_ url: URL, into host: PDFReaderHost) {
        host.loadedURL = url
        host.pdfView.document = PDFDocument(url: url)
        host.pdfView.autoScales = true
        DispatchQueue.main.async { reader.attach(host.pdfView) }
    }
    final class Coordinator {
        let reader: PDFReaderState
        var observers: [NSObjectProtocol] = []
        init(reader: PDFReaderState) { self.reader = reader }
        func observe(_ view: PDFView) {
            for name in [Notification.Name.PDFViewPageChanged, Notification.Name.PDFViewScaleChanged] {
                observers.append(NotificationCenter.default.addObserver(forName: name, object: view, queue: .main) { [weak self] _ in
                    Task { @MainActor in self?.reader.refresh() }
                })
            }
        }
        deinit { for observer in observers { NotificationCenter.default.removeObserver(observer) } }
    }
}

struct PDFReaderPanel: View {
    let url: URL
    @StateObject private var reader = PDFReaderState()
    @EnvironmentObject private var preferences: AppPreferences
    private var size: String {
        let bytes = (try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
        return ByteCountFormatter.string(fromByteCount: Int64(bytes), countStyle: .file)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 12) {
                Image(systemName: "doc.text.fill").foregroundStyle(preferences.accent)
                VStack(alignment: .leading, spacing: 2) {
                    Text(url.lastPathComponent).font(.subheadline.weight(.semibold)).lineLimit(1).truncationMode(.middle)
                    Text("\(reader.pageCount) pages · \(size)").font(.caption).foregroundStyle(.secondary)
                }
                Spacer()
                Button { NSWorkspace.shared.open(url) } label: { Label("Open in Preview", systemImage: "arrow.up.forward.app") }
                    .controlSize(.small)
            }
            HStack(spacing: 12) {
                Text("Pages").font(.caption.weight(.medium)).foregroundStyle(.secondary)
                    .frame(width: 134, alignment: .leading)
                Spacer()
                Button(action: reader.previous) { Image(systemName: "chevron.left") }.fastHelp("Previous page").accessibilityLabel("Previous page").disabled(reader.page <= 1)
                Text("\(reader.page) / \(reader.pageCount)").font(.caption.monospacedDigit()).frame(minWidth: 65)
                Button(action: reader.next) { Image(systemName: "chevron.right") }.fastHelp("Next page").accessibilityLabel("Next page").disabled(reader.page >= reader.pageCount)
                Spacer()
                Button(action: reader.zoomOut) { Image(systemName: "minus.magnifyingglass") }.fastHelp("Zoom out").accessibilityLabel("Zoom out")
                Button("\(reader.zoom)", action: reader.fit).font(.caption.monospacedDigit()).frame(minWidth: 40)
                Button(action: reader.zoomIn) { Image(systemName: "plus.magnifyingglass") }.fastHelp("Zoom in").accessibilityLabel("Zoom in")
            }
            .buttonStyle(.borderless)
            .accessibilityElement(children: .contain)
            PDFReaderCanvas(url: url, reader: reader)
                .frame(height: 480)
                .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Color.primary.opacity(0.08)))
        }
        .padding(18)
        .studioCard()
        .id(url)
    }
}
