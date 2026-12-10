import SwiftUI
import PDFKit
import AppKit

@MainActor final class PDFCompareState: ObservableObject {
    weak var before: PDFView?
    weak var after: PDFView?
    var syncing = false
    func zoom(_ multiplier: CGFloat) {
        guard let before, let after else { return }
        syncing = true
        let scale = min(8, max(0.1, before.scaleFactor * multiplier))
        for view in [before, after] { view.autoScales = false; view.scaleFactor = scale }
        syncing = false
        synchronize(from: before)
    }
    func fit() {
        guard let before, let after else { return }
        syncing = true
        for view in [before, after] { view.autoScales = true }
        syncing = false
        synchronize(from: before)
    }
    func go(to index: Int) {
        syncing = true
        for view in [before, after] { if let page = view?.document?.page(at: index) { view?.go(to: page) } }
        syncing = false
    }
    func synchronize(from source: PDFView) {
        guard !syncing, let before, let after else { return }
        let target = source === before ? after : before
        guard let destination = source.currentDestination, let page = destination.page, let doc = source.document else { return }
        let index = doc.index(for: page)
        guard let targetPage = target.document?.page(at: index) else { return }
        syncing = true
        if abs(source.scaleFactor - target.scaleFactor) > 0.001 { target.autoScales = false; target.scaleFactor = source.scaleFactor }
        let current = target.currentDestination
        if current?.page !== targetPage || abs((current?.point.x ?? -999) - destination.point.x) > 1 || abs((current?.point.y ?? -999) - destination.point.y) > 1 {
            target.go(to: PDFDestination(page: targetPage, at: destination.point))
        }
        syncing = false
    }
}

struct PDFComparisonCanvas: NSViewRepresentable {
    let original: PDFDocument
    let compressed: PDFDocument
    @ObservedObject var sync: PDFCompareState
    func makeCoordinator() -> Coordinator { Coordinator(sync) }
    func makeNSView(context: Context) -> NSView {
        let host = NSView()
        let a = PDFView(), b = PDFView()
        for v in [a, b] { v.autoScales = true; v.displayMode = .singlePageContinuous; v.backgroundColor = .underPageBackgroundColor; v.translatesAutoresizingMaskIntoConstraints = false; host.addSubview(v) }
        NSLayoutConstraint.activate([a.leadingAnchor.constraint(equalTo: host.leadingAnchor), a.topAnchor.constraint(equalTo: host.topAnchor), a.bottomAnchor.constraint(equalTo: host.bottomAnchor), a.widthAnchor.constraint(equalTo: b.widthAnchor), b.leadingAnchor.constraint(equalTo: a.trailingAnchor, constant: 8), b.trailingAnchor.constraint(equalTo: host.trailingAnchor), b.topAnchor.constraint(equalTo: host.topAnchor), b.bottomAnchor.constraint(equalTo: host.bottomAnchor)])
        a.document = original; b.document = compressed
        sync.before = a; sync.after = b
        context.coordinator.observe(a, b)
        return host
    }
    func updateNSView(_ host: NSView, context: Context) {
        if sync.before?.document !== original { sync.before?.document = original }
        if sync.after?.document !== compressed { sync.after?.document = compressed }
    }
    @MainActor final class Coordinator {
        let sync: PDFCompareState
        var tokens: [NSObjectProtocol] = []
        init(_ sync: PDFCompareState) { self.sync = sync }
        @MainActor func observe(_ a: PDFView, _ b: PDFView) {
            for name in [Notification.Name.PDFViewScaleChanged, Notification.Name.PDFViewPageChanged, NSView.boundsDidChangeNotification] {
                tokens.append(NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { [weak self, weak a, weak b] notification in
                    MainActor.assumeIsolated {
                        guard let self, let a, let b, let object = notification.object as? NSView else { return }
                        if object === a || object === a.documentView?.enclosingScrollView?.contentView { self.sync.synchronize(from: a) }
                        else if object === b || object === b.documentView?.enclosingScrollView?.contentView { self.sync.synchronize(from: b) }
                    }
                })
            }
            a.documentView?.enclosingScrollView?.contentView.postsBoundsChangedNotifications = true
            b.documentView?.enclosingScrollView?.contentView.postsBoundsChangedNotifications = true
        }
        deinit { tokens.forEach(NotificationCenter.default.removeObserver) }
    }
}
