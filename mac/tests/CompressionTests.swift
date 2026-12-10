import AppKit
import PDFKit
import ImageIO
import UniformTypeIdentifiers

@main struct Tests {
    static func main() throws {
        let folder = URL(fileURLWithPath: CommandLine.arguments[1]); try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 1600, pixelsHigh: 1000, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
        let pixels = bitmap.bitmapData!
        for y in 0..<1000 { for x in 0..<1600 { let i = y * bitmap.bytesPerRow + x * 4; pixels[i] = UInt8(x % 256); pixels[i+1] = UInt8(y % 256); pixels[i+2] = UInt8((x+y)%256); pixels[i+3] = x < 800 ? 128 : 255 } }
        let png = folder.appendingPathComponent("fixture.png"); let original = bitmap.representation(using: .png, properties: [:])!; try original.write(to: png)
        let (jpeg, ext) = try CompressionEngine.image(png, format: "JPEG", quality: 0.65, maxEdge: 800)
        let src = CGImageSourceCreateWithData(jpeg as CFData, nil)!; let img = CGImageSourceCreateImageAtIndex(src, 0, nil)!
        precondition(ext == "jpg" && img.width == 800 && img.height == 500)
        let (alpha, _) = try CompressionEngine.image(png, format: "Auto", quality: 0.8, maxEdge: 800)
        let ai = CGImageSourceCreateImageAtIndex(CGImageSourceCreateWithData(alpha as CFData, nil)!, 0, nil)!
        precondition(ai.alphaInfo != .none && ai.alphaInfo != .noneSkipLast)
        let first = try CompressionEngine.save(jpeg, original: png, folder: folder, ext: "jpg")
        let second = try CompressionEngine.save(jpeg, original: png, folder: folder, ext: "jpg")
        precondition(first != second)
        let unchanged = try Data(contentsOf: png); precondition(unchanged == original)
        let pdfURL = folder.appendingPathComponent("fixture.pdf")
        var box = CGRect(x: 0, y: 0, width: 600, height: 800)
        let context = CGContext(pdfURL as CFURL, mediaBox: &box, nil)!
        context.beginPDFPage(nil)
        let opaque = CGContext(data: nil, width: 1600, height: 1000, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
        opaque.setFillColor(CGColor(gray: 1, alpha: 1)); opaque.fill(CGRect(x: 0, y: 0, width: 1600, height: 1000)); opaque.draw(bitmap.cgImage!, in: CGRect(x: 0, y: 0, width: 1600, height: 1000))
        context.draw(opaque.makeImage()!, in: CGRect(x: 30, y: 200, width: 540, height: 400))
        let graphics = NSGraphicsContext(cgContext: context, flipped: false); NSGraphicsContext.saveGraphicsState(); NSGraphicsContext.current = graphics
        ("Selectable PDF text 123" as NSString).draw(at: NSPoint(x: 30, y: 700), withAttributes: [.font: NSFont.systemFont(ofSize: 24), .foregroundColor: NSColor.black])
        NSGraphicsContext.restoreGraphicsState(); context.endPDFPage(); context.closePDF()
        let pdf = PDFDocument(url: pdfURL)!
        let annotation = PDFAnnotation(bounds: CGRect(x: 20, y: 20, width: 100, height: 40), forType: .link, withProperties: nil); annotation.url = URL(string: "https://example.com"); pdf.page(at: 0)!.addAnnotation(annotation); pdf.write(to: pdfURL)
        for screen in [true, false] {
            let data = try CompressionEngine.pdf(pdfURL, screen: screen); let result = PDFDocument(data: data)!
            precondition(result.pageCount == 1 && result.string!.contains("Selectable PDF text 123"))
            precondition(result.page(at: 0)!.annotations.contains { $0.url?.absoluteString == "https://example.com" })
            try data.write(to: folder.appendingPathComponent(screen ? "balanced.pdf" : "quality.pdf"))
            let preview = result.page(at: 0)!.thumbnail(of: NSSize(width: 600, height: 800), for: .mediaBox)
            try NSBitmapImageRep(data: preview.tiffRepresentation!)!.representation(using: .png, properties: [:])!.write(to: folder.appendingPathComponent(screen ? "balanced.png" : "quality.png"))
            print("PDF mode \(screen): \(try Data(contentsOf: pdfURL).count) -> \(data.count), text and link preserved")
        }
        let bad = folder.appendingPathComponent("bad.pdf"); try Data("bad".utf8).write(to: bad)
        do { _ = try CompressionEngine.pdf(bad, screen: true); fatalError("Accepted corrupt PDF") } catch {}
        print("PASS: resize, alpha, JPEG, unique outputs, original preservation, PDF modes/text/links, corrupt PDF")
    }
}
