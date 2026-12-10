import AppKit
import PDFKit
import ImageIO

@main struct IlyToolsSmokeTests {
    static func require(_ condition: @autoclosure () -> Bool, _ message: String) {
        if !condition() { fatalError(message) }
    }
    static func image(_ color: NSColor, path: URL) throws {
        let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 320, pixelsHigh: 240, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
        let context = NSGraphicsContext(bitmapImageRep: bitmap)!
        NSGraphicsContext.saveGraphicsState(); NSGraphicsContext.current = context
        color.setFill(); NSRect(x: 0, y: 0, width: 320, height: 240).fill()
        context.flushGraphics(); NSGraphicsContext.restoreGraphicsState()
        try bitmap.representation(using: .png, properties: [:])!.write(to: path)
    }
    @MainActor static func main() throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("IlyTools-Smoke-" + UUID().uuidString)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let a = directory.appendingPathComponent("a.png"), b = directory.appendingPathComponent("b.png")
        try image(.red, path: a); try image(.blue, path: b)
        let original = try Data(contentsOf: a)
        let svg = directory.appendingPathComponent("vector.svg")
        try Data("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"80\" height=\"40\" viewBox=\"0 0 80 40\"><rect width=\"40\" height=\"40\" fill=\"#ff0000\"/></svg>".utf8).write(to: svg)
        let (svgPNG, _) = try ConverterEngine.convert(svg, format: "PNG", quality: 1, edge: 0)
        let svgRep = NSBitmapImageRep(data: svgPNG)!
        require(svgRep.pixelsWide == 80 && svgRep.pixelsHigh == 40, "SVG intrinsic dimensions changed")
        require(svgRep.colorAt(x: 10, y: 20)!.redComponent > 0.9, "SVG shape missing")
        require(svgRep.colorAt(x: 70, y: 20)!.alphaComponent < 0.01, "SVG transparency lost")
        let (svgJPEG, _) = try ConverterEngine.convert(svg, format: "JPEG", quality: 1, edge: 40)
        let svgJPEGRep = NSBitmapImageRep(data: svgJPEG)!
        require(svgJPEGRep.pixelsWide == 40 && svgJPEGRep.pixelsHigh == 20, "SVG resize failed")
        require(svgJPEGRep.colorAt(x: 35, y: 10)!.greenComponent > 0.9, "SVG JPEG white background failed")
        try Data("invalid svg".utf8).write(to: svg)
        do { _ = try ConverterEngine.convert(svg, format: "PNG", quality: 1, edge: 0); fatalError("Invalid SVG accepted") } catch {}
        print("PASS SVG dimensions, shapes, alpha, resize, JPEG background and invalid file")
        let policy = OutputPolicy(folder: directory.appendingPathComponent("out"), suffix: "_test", replace: false)
        let (jpeg, ext) = try ConverterEngine.convert(a, format: "JPEG", quality: 0.7, edge: 0)
        require(ext == "jpg" && jpeg.count > 0, "Image conversion failed")
        let saved = try policy.save(jpeg, stem: "a", ext: ext)
        let second = try policy.save(jpeg, stem: "a", ext: ext)
        require(saved != second && FileManager.default.fileExists(atPath: second.path), "Collision handling failed")
        let replacement = OutputPolicy(folder: policy.folder, suffix: "_test", replace: true)
        let replaced = try replacement.save(Data("new output".utf8), stem: "a", ext: ext)
        let replacedData = try Data(contentsOf: replaced)
        require(replaced == saved && replacedData == Data("new output".utf8), "Replace output failed")
        let safeEmptySuffix = OutputPolicy(folder: directory, suffix: "", replace: true)
        let safeOutput = try safeEmptySuffix.save(jpeg, stem: "a", ext: "png")
        require(safeOutput != a, "Empty suffix would overwrite original")
        let compressed = try CompressionEngine.image(a, format: "JPEG", quality: 0.4, maxEdge: 160)
        require(compressed.0.count > 0, "Image compression failed")
        for action in ImageAction.allCases {
            let output = try ImageToolsEngine.run(action, url: a, policy: policy, format: "PNG", quality: 0.8, edge: 160, ratio: "1:1", anchor: "Center", rotation: 90, flip: "Horizontal")
            guard let source = CGImageSourceCreateWithURL(output as CFURL, nil), let props = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any] else { fatalError("\(action.rawValue) output cannot be decoded") }
            let width = props[kCGImagePropertyPixelWidth] as? Int ?? 0
            let height = props[kCGImagePropertyPixelHeight] as? Int ?? 0
            if action == .resize { require(max(width, height) == 160, "Resize dimensions wrong") }
            if action == .crop { require(width == height, "Crop ratio wrong") }
            if action == .rotate { require(width == 240 && height == 320, "Rotate dimensions wrong") }
            if action == .flip { require(width == 320 && height == 240, "Flip dimensions wrong") }
            print("PASS: \(action.rawValue)")
        }
        let imageAfterCompression = try Data(contentsOf: a)
        require(imageAfterCompression == original, "Original image changed")
        let pdf = PDFDocument()
        pdf.insert(PDFPage(image: NSImage(contentsOf: a)!)!, at: 0)
        pdf.insert(PDFPage(image: NSImage(contentsOf: b)!)!, at: 1)
        let source = directory.appendingPathComponent("source.pdf")
        require(pdf.write(to: source), "Could not make sample PDF")
        let readerView = PDFView(frame: NSRect(x: 0, y: 0, width: 800, height: 600))
        readerView.document = PDFDocument(url: source)
        readerView.autoScales = true
        let reader = PDFReaderState()
        reader.attach(readerView)
        require(reader.pageCount == 2 && reader.page == 1, "PDF preview did not load both pages")
        reader.next()
        require(reader.page == 2, "PDF preview next-page control failed")
        reader.previous()
        require(reader.page == 1, "PDF preview previous-page control failed")
        reader.zoomIn()
        require(reader.zoom != "Fit", "PDF preview zoom control failed")
        reader.fit()
        require(reader.zoom == "Fit", "PDF preview fit control failed")
        let pdfModel = PDFToolModel(.merge)
        pdfModel.add([source])
        require(pdfModel.selectedFile == source && pdfModel.files == [source], "PDF tool did not select the added document")
        print("PASS: PDF preview, page navigation, zoom, selection")
        let actions: [PDFAction] = [.merge, .split, .compress, .toImages, .fromImages, .rotate, .watermark, .pageNumbers]
        for action in actions {
            let files = action.acceptsImages ? [a, b] : action == .merge ? [source, source] : [source]
            let results = PDFToolsEngine.run(action, files: files, policy: policy, rotation: 90, format: "PNG", mark: "TEST", screen: true)
            require(!results.isEmpty, "\(action.rawValue) gave no result")
            for item in results {
                if action == .compress && item.status.hasPrefix("Already compact") { continue }
                require(item.output != nil, "\(action.rawValue) failed: \(item.status)")
                require(FileManager.default.fileExists(atPath: item.output!.path), "\(action.rawValue) output missing")
            }
            if action == .merge { require(PDFDocument(url: results[0].output!)?.pageCount == 4, "Merge lost pages") }
            if action == .split { require(results.count == 2, "Split lost pages") }
            if action == .toImages { require(results.count == 2, "PDF image export lost pages") }
            if action == .fromImages { require(PDFDocument(url: results[0].output!)?.pageCount == 2, "Images to PDF lost pages") }
            if action == .rotate { require(PDFDocument(url: results[0].output!)?.page(at: 0)?.rotation == 90, "Rotation failed") }
            if action == .watermark { require((PDFDocument(url: results[0].output!)?.page(at: 0)?.annotations.count ?? 0) > 0, "Watermark missing") }
            if action == .pageNumbers { require((PDFDocument(url: results[0].output!)?.page(at: 0)?.annotations.count ?? 0) > 0, "Page number missing") }
            print("PASS: \(action.rawValue)")
        }
        let imageAfterPDF = try Data(contentsOf: a)
        require(imageAfterPDF == original, "Original image changed after PDF tools")
        print("PASS: converter, compressor, collision handling, originals unchanged")
        let engine = URL(fileURLWithPath: "/Users/adzim/Documents/Codex/2026-10-21/de/work/IlyTools.app/Contents/Resources/AIEngine")
        let decoded = try EnhanceEngine.decode(a)
        let enhanced = try EnhanceEngine.run(image: decoded, scale: 2, engine: engine, job: EnhanceJob()) { _ in }
        require(enhanced.width == decoded.width * 2 && enhanced.height == decoded.height * 2, "AI Enhance scale failed")
        print("PASS: local AI Enhance engine")
    }
}
