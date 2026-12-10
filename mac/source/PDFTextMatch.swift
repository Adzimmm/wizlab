import AppKit
import CoreText
import PDFKit
import Vision

// Text that lives in pixels (scans, images, flattened designs) and replacement text drawn with local fonts.
//
// Image text is edited the way a retoucher would: the old letters are removed from the pixels by filling them with the
// surrounding background, and the new text is drawn into those pixels with the font, size, spacing and colour detected
// from the original letters. The repaired area is added as a small patch (a CoreGraphics PDF page imported as a form
// XObject) that also carries invisible real text, so the line stays searchable and selectable.

// MARK: - Local fonts

/// A local font face, optionally pinned to an optical size for variable fonts that have an `opsz` axis.
struct FontFace: Hashable, Sendable {
    var postScriptName: String
    var opticalSize: Double? = nil
    static let opszAxis = 0x6F70_737A

    func ctFont(size: CGFloat) -> CTFont {
        let base = CTFontCreateWithName(postScriptName as CFString, size, nil)
        guard let opticalSize else { return base }
        let descriptor = CTFontDescriptorCreateCopyWithVariation(CTFontCopyFontDescriptor(base), NSNumber(value: Self.opszAxis) as CFNumber, CGFloat(opticalSize))
        return CTFontCreateWithFontDescriptor(descriptor, size, nil)
    }
    func nsFont(size: CGFloat) -> NSFont { ctFont(size: size) as NSFont }
    var familyName: String { CTFontCopyFamilyName(ctFont(size: 12)) as String }
    /// Style shown in the panel. Variable instances pinned to an optical size get a plain name ("Bold · Display").
    var styleName: String {
        let font = ctFont(size: 12)
        var name = (CTFontCopyName(font, kCTFontStyleNameKey) as String?) ?? "Regular"
        if name.isEmpty || name.contains("Optical size") || name.contains("Weight") {
            let traits = (CTFontCopyTraits(font) as? [CFString: Any]) ?? [:]
            let weight = (traits[kCTFontWeightTrait] as? NSNumber)?.doubleValue ?? 0
            let italic = ((traits[kCTFontSymbolicTrait] as? NSNumber)?.uint32Value ?? 0) & CTFontSymbolicTraits.traitItalic.rawValue != 0
            let names: [(Double, String)] = [(-0.8, "ExtraLight"), (-0.6, "Thin"), (-0.4, "Light"), (0, "Regular"), (0.23, "Medium"), (0.3, "SemiBold"), (0.4, "Bold"), (0.56, "ExtraBold"), (0.62, "Black")]
            name = (names.min { abs($0.0 - weight) < abs($1.0 - weight) }?.1 ?? "Regular") + (italic ? " Italic" : "")
            if name == "Regular Italic" { name = "Italic" }
        }
        if let opticalSize { name += opticalSize >= 24 ? " · Display" : " · Text" }
        return name
    }
    var displayName: String { styleName == "Regular" ? familyName : "\(familyName) \(styleName)" }
    /// Underline and strikethrough bars for `line` drawn from `origin` (baseline start), in the same units as the font.
    static func decorations(font: CTFont, line: CTLine, origin: CGPoint, underline: Bool, strike: Bool) -> [CGRect] {
        guard underline || strike else { return [] }
        let width = CGFloat(CTLineGetTypographicBounds(line, nil, nil, nil) - CTLineGetTrailingWhitespaceWidth(line))
        guard width > 0 else { return [] }
        let size = CTFontGetSize(font)
        let thickness = max(CTFontGetUnderlineThickness(font), size * 0.05)
        var rects: [CGRect] = []
        if underline {
            let position = CTFontGetUnderlinePosition(font) < 0 ? CTFontGetUnderlinePosition(font) : -size * 0.1
            rects.append(CGRect(x: origin.x, y: origin.y + position - thickness / 2, width: width, height: thickness))
        }
        if strike {
            let middle = (CTFontGetXHeight(font) > 0 ? CTFontGetXHeight(font) : size * 0.5) / 2
            rects.append(CGRect(x: origin.x, y: origin.y + middle - thickness / 2, width: width, height: thickness))
        }
        return rects
    }
    var isInstalled: Bool { LocalFonts.postScriptNames.contains(postScriptName) }
}

enum LocalFonts {
    struct Member: Hashable, Sendable {
        let postScriptName: String
        let style: String
        let weight: Double
        let italic: Bool
    }

    static let postScriptNames: Set<String> = Set((CTFontManagerCopyAvailablePostScriptNames() as? [String]) ?? [])

    /// Installed font families, as shown in the Text Styles font menu.
    static let familyNames: [String] = ((CTFontManagerCopyAvailableFontFamilyNames() as? [String]) ?? [])
        .filter { !$0.hasPrefix(".") }
        .sorted { $0.localizedStandardCompare($1) == .orderedAscending }

    private static let lock = NSLock()
    nonisolated(unsafe) private static var memberCache: [String: [Member]] = [:]

    static func members(of family: String) -> [Member] {
        lock.lock(); defer { lock.unlock() }
        if let cached = memberCache[family] { return cached }
        let request = CTFontDescriptorCreateWithAttributes([kCTFontFamilyNameAttribute: family] as CFDictionary)
        let collection = CTFontCollectionCreateWithFontDescriptors([request] as CFArray, nil)
        let descriptors = (CTFontCollectionCreateMatchingFontDescriptors(collection) as? [CTFontDescriptor]) ?? []
        var result: [Member] = []
        var seen = Set<String>()
        for descriptor in descriptors {
            guard let name = CTFontDescriptorCopyAttribute(descriptor, kCTFontNameAttribute) as? String, !name.hasPrefix("."), seen.insert(name).inserted else { continue }
            let style = (CTFontDescriptorCopyAttribute(descriptor, kCTFontStyleNameAttribute) as? String) ?? "Regular"
            let traits = (CTFontDescriptorCopyAttribute(descriptor, kCTFontTraitsAttribute) as? [CFString: Any]) ?? [:]
            let weight = (traits[kCTFontWeightTrait] as? NSNumber)?.doubleValue ?? 0
            let symbolic = (traits[kCTFontSymbolicTrait] as? NSNumber)?.uint32Value ?? 0
            result.append(Member(postScriptName: name, style: style, weight: weight, italic: symbolic & CTFontSymbolicTraits.traitItalic.rawValue != 0))
        }
        result.sort { ($0.italic ? 1 : 0, $0.weight) < ($1.italic ? 1 : 0, $1.weight) }
        memberCache[family] = result
        return result
    }

    /// Picks the member of a family closest to the requested weight (-1...1, 0 regular, 0.4 bold) and slant.
    static func face(family: String, weight: Double, italic: Bool) -> FontFace? {
        let all = members(of: family)
        let pool = all.filter { $0.italic == italic }.isEmpty ? all : all.filter { $0.italic == italic }
        guard let best = pool.min(by: { abs($0.weight - weight) < abs($1.weight - weight) }) else { return nil }
        return FontFace(postScriptName: best.postScriptName)
    }

    /// Faces that are reasonable candidates for Latin text in documents (no CJK, Indic, Arabic, emoji or symbol faces).
    static let matchingFaces: [String] = {
        // CJK faces are left out entirely. Faces for other scripts are kept only when they are also full Latin fonts
        // (Arial, Helvetica and Inter cover Arabic, Hebrew or Greek too); script faces that only borrow a few Latin
        // letters (Bangla MN, Thonburi, …) are left out.
        let cjk: Set<String> = ["ja", "zh", "ko"]
        let otherScripts: Set<String> = ["th","hi","bn","ta","te","ml","kn","gu","pa","or","si","my","km","lo","am","ar","fa","ur","he","hy","ka","bo","dv","iu","chr","mr","ne","sa","ti","yi"]
        let latin: Set<String> = ["fr","de","es","it","pt","nl","pl","cs","sk","hu","ro","tr","sv","da","fi","nb","hr","sl","lt","lv","et","ms","id","ca"]
        func base(_ code: String) -> String { String(code.prefix { $0 != "-" && $0 != "_" }) }
        let scriptFamily = try? NSRegularExpression(pattern: "( MN$|Sangam|Bangla|Gujarati|Gurmukhi|Kannada|Malayalam|Oriya|Odia|Tamil|Telugu|Sinhala|Myanmar|Khmer|Devanagari|Thonburi|Ayuthaya|Krungthep|Silom|Sathu|Sukhumvit|Kohinoor|Mukta|^ITF|Shree|InaiMathi|Lohit|Hebrew|Raanana|Corsiva|Arabic|Kufi|Geeza|Baghdad|Damascus|Farah|Farisi|Mishafi|Nadeem|Waseem|Diwan|Muna|^Sana$|Beirut|^Al |Kefa|Mshtakan|Kailasa|Euphemia|Plantagenet|Braille|Apple Symbols|^Symbol|Webdings|Wingdings|Dingbats|Ornaments|STIX|Hiragino|PingFang|Heiti|Songti|Kaiti|Libian|Lantinghei|Yuanti|Yuppy|Hannotate|HanziPen|Weibei|Wawati|Xingkai|BiauKai|LiHei|LiSong|LiGothic|AppleGothic|Myungjo|SD Gothic|Nanum|GungSeo|HeadLine|PilGi|Osaka|Toppan|Tsukushi|Klee|YuGothic|YuMincho|YuKyokasho|Noto Sans (?!Mono|Display)[A-Z]|Noto Serif (?!Display)[A-Z]|Lao )")
        var result: [String] = []
        for name in postScriptNames where !name.hasPrefix(".") && !name.hasPrefix("LastResort") {
            let font = CTFontCreateWithName(name as CFString, 12, nil)
            if CTFontGetSymbolicTraits(font).contains(.traitColorGlyphs) { continue }
            let languages = (CTFontCopySupportedLanguages(font) as? [String]) ?? []
            if languages.contains(where: { cjk.contains(base($0)) && !$0.contains("Latn") }) { continue }
            let familyName = CTFontCopyFamilyName(font) as String
            if let scriptFamily, scriptFamily.firstMatch(in: familyName, range: NSRange(familyName.startIndex..., in: familyName)) != nil { continue }
            let latinCount = languages.filter { latin.contains($0) }.count
            if latinCount < 12 && languages.contains(where: { otherScripts.contains(base($0)) && !$0.contains("Latn") }) { continue }
            var chars: [UniChar] = Array("Aaeo".utf16), glyphs = [CGGlyph](repeating: 0, count: 4)
            guard CTFontGetGlyphsForCharacters(font, &chars, &glyphs, 4) else { continue }
            result.append(name)
        }
        return result.sorted()
    }()

    /// Optical-size ranges of the matching faces that are variable fonts with an `opsz` axis.
    static let opticalSizes: [String: ClosedRange<Double>] = {
        var result: [String: ClosedRange<Double>] = [:]
        for name in matchingFaces { if let range = opticalSizeRange(name) { result[name] = range } }
        return result
    }()

    /// The optical-size axis range of a variable font, when it has one.
    static func opticalSizeRange(_ postScriptName: String) -> ClosedRange<Double>? {
        let font = CTFontCreateWithName(postScriptName as CFString, 12, nil)
        guard let axes = CTFontCopyVariationAxes(font) as? [[CFString: Any]] else { return nil }
        for axis in axes where (axis[kCTFontVariationAxisIdentifierKey] as? NSNumber)?.intValue == FontFace.opszAxis {
            guard let low = (axis[kCTFontVariationAxisMinimumValueKey] as? NSNumber)?.doubleValue,
                  let high = (axis[kCTFontVariationAxisMaximumValueKey] as? NSNumber)?.doubleValue, high > low else { return nil }
            return low...high
        }
        return nil
    }

    private static func squash(_ s: String) -> String { s.lowercased().filter { $0.isLetter || $0.isNumber } }
    private static let familyIndex: [String: String] = {
        var index: [String: String] = [:]
        for family in familyNames { index[squash(family)] = family }
        return index
    }()

    /// Maps a PDF font name (for example "ABCDEF+Calibri-Bold", "Arial,BoldItalic", "TimesNewRomanPSMT") to an installed face.
    /// `exact` is false when the family is not installed and a similar standard family is used instead.
    static func resolve(pdfName raw: String, bold: Bool, italic: Bool, serif: Bool, fixed: Bool) -> (face: FontFace, exact: Bool) {
        var name = raw
        if name.count > 7, name[name.index(name.startIndex, offsetBy: 6)] == "+", name.prefix(6).allSatisfy({ $0.isUppercase }) { name = String(name.dropFirst(7)) }
        let lower = name.lowercased()
        let wantsBold = bold || lower.contains("bold") || lower.contains("black") || lower.contains("heavy") || lower.contains("semibold") || lower.contains("demi")
        let wantsItalic = italic || lower.contains("italic") || lower.contains("oblique")
        if !name.isEmpty, postScriptNames.contains(name) { return (FontFace(postScriptName: name), true) }
        var family = name
        if let cut = family.firstIndex(where: { $0 == "," || $0 == "-" }) { family = String(family[..<cut]) }
        for suffix in ["PSMT", "MT", "PS", "Std", "Pro", "LT"] where family.hasSuffix(suffix) && family.count > suffix.count + 2 { family = String(family.dropLast(suffix.count)) }
        var weight: Double = wantsBold ? 0.4 : 0
        if lower.contains("light") { weight = -0.4 } else if lower.contains("medium") { weight = 0.23 } else if lower.contains("semibold") || lower.contains("demi") { weight = 0.3 } else if lower.contains("black") || lower.contains("heavy") { weight = 0.62 }
        for key in [squash(family), squash(family.replacingOccurrences(of: "New", with: " New"))] {
            if let installed = familyIndex[key], let face = face(family: installed, weight: weight, italic: wantsItalic) { return (face, true) }
        }
        let fallbackFamily = fixed ? "Courier New" : serif ? "Times New Roman" : (familyNames.contains("Arial") ? "Arial" : "Helvetica")
        let face = face(family: fallbackFamily, weight: weight, italic: wantsItalic) ?? FontFace(postScriptName: "Helvetica")
        return (face, false)
    }
}

// MARK: - Page scan

/// One recognised line of image text.
struct OCRTextLine: Sendable, Identifiable {
    let id: Int
    let text: String
    /// Raster pixels, origin bottom-left.
    let rasterRect: CGRect
    /// PDF user space.
    let userRect: CGRect
    /// Mostly under a visible text object: that text is edited as a text object instead.
    var coveredByText = false
}

/// A page rendered at the resolution of its images, with the text Vision recognised in it.
final class PDFPageScan: @unchecked Sendable {
    let pageIndex: Int
    let width: Int
    let height: Int
    /// RGBA, premultiplied, sRGB, row 0 at the top.
    let pixels: [UInt8]
    /// Raster pixels per PDF point.
    let scale: CGFloat
    /// Raster pixels (origin bottom-left) to PDF user space.
    let rasterToUser: CGAffineTransform
    let lines: [OCRTextLine]
    /// Pictures (photos, logos, QR codes) found in the pixels, outside the text lines.
    let pictures: [ScanPicture]

    init(pageIndex: Int, width: Int, height: Int, pixels: [UInt8], scale: CGFloat, rasterToUser: CGAffineTransform, lines: [OCRTextLine], pictures: [ScanPicture] = []) {
        self.pageIndex = pageIndex; self.width = width; self.height = height; self.pixels = pixels
        self.scale = scale; self.rasterToUser = rasterToUser; self.lines = lines; self.pictures = pictures
    }

    /// The smallest picture containing `point` (user space).
    func picture(at point: CGPoint) -> ScanPicture? {
        pictures.filter { $0.userRect.contains(point) }.min { $0.userRect.width * $0.userRect.height < $1.userRect.width * $1.userRect.height }
    }

    /// 0 left, 1 centre, 2 right: how `line` lines up with the lines just above and below it.
    func alignment(of line: OCRTextLine) -> Int {
        let r = line.userRect, h = max(1, r.height), tolerance = h * 0.6
        var left = 0, centre = 0, right = 0
        for other in lines where other.id != line.id && !other.coveredByText {
            let o = other.userRect
            guard abs(o.midY - r.midY) < h * 4, o.height > h * 0.6, o.height < h * 1.6 else { continue }
            let sameLeft = abs(o.minX - r.minX) < tolerance, sameCentre = abs(o.midX - r.midX) < tolerance, sameRight = abs(o.maxX - r.maxX) < tolerance
            if sameLeft { left += 1 } else if sameCentre { centre += 1 } else if sameRight { right += 1 }
        }
        if centre > 0 && centre >= left && centre >= right { return 1 }
        if right > 0 && right > left { return 2 }
        return 0
    }

    /// The line under `point` (user space), or the nearest one within half a line height.
    func line(near point: CGPoint, includeCovered: Bool = false) -> OCRTextLine? {
        let lines = includeCovered ? self.lines : self.lines.filter { !$0.coveredByText }
        if let hit = lines.filter({ $0.userRect.insetBy(dx: -2, dy: -2).contains(point) }).min(by: { $0.userRect.width * $0.userRect.height < $1.userRect.width * $1.userRect.height }) { return hit }
        var best: OCRTextLine?
        var bestDistance = CGFloat.greatestFiniteMagnitude
        for line in lines {
            let r = line.userRect
            let reach = max(4, min(r.width, r.height) * 0.6)
            let dx = max(r.minX - point.x, 0, point.x - r.maxX), dy = max(r.minY - point.y, 0, point.y - r.maxY)
            guard dx <= reach, dy <= reach else { continue }
            let distance = hypot(dx, dy)
            if distance < bestDistance { bestDistance = distance; best = line }
        }
        return best
    }
}

/// A picture inside a scanned page or image (photo, logo, QR code), found from the pixels.
struct ScanPicture: Sendable, Identifiable {
    let id: Int
    /// Raster pixels, origin bottom-left.
    let rasterRect: CGRect
    /// PDF user space.
    let userRect: CGRect
}

/// Analysis of the letters of one line inside the page raster.
struct InkAnalysis: Sendable {
    /// Crop in raster memory coordinates (row 0 at the top).
    let cropX: Int, cropRow: Int, cropW: Int, cropH: Int
    /// Ink coverage 0...1 of the line's own letters, crop memory order.
    let coverage: [Float]
    /// Pixels to repaint with background before drawing the new text.
    let erase: [Bool]
    /// Ink bounds within the crop (memory coordinates, end exclusive).
    let inkX0: Int, inkY0: Int, inkX1: Int, inkY1: Int
    let background: [Float]
    let ink: [Float]
    var inkColor: [Int] { ink.map { Int($0.rounded()) } }
    var backgroundColor: [Int] { background.map { Int($0.rounded()) } }
}

/// Font, size and placement detected for a line of image text, in raster pixels.
struct InkFontMatch: Sendable {
    let face: FontFace
    let sizePx: CGFloat
    let trackingPx: CGFloat
    /// Baseline, raster y (origin bottom-left).
    let baselineY: CGFloat
    let inkLeft: CGFloat
    let inkRight: CGFloat
    let score: Float
}

enum PDFInkText {
    private static let warmLock = NSLock()
    nonisolated(unsafe) private static var warmed = false
    /// Loads the OCR model and the font list in the background, once per launch. The first OCR after installing a new
    /// version can otherwise take close to a minute while macOS prepares the recognition model.
    static func warmUp() {
        warmLock.lock(); defer { warmLock.unlock() }
        guard !warmed else { return }
        warmed = true
        Task.detached(priority: .userInitiated) {
            let width = 160, height = 48
            if let ctx = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) {
                ctx.setFillColor(CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1)); ctx.fill(CGRect(x: 0, y: 0, width: width, height: height))
                let line = CTLineCreateWithAttributedString(NSAttributedString(string: "Ready", attributes: [kCTFontAttributeName as NSAttributedString.Key: CTFontCreateWithName("Helvetica" as CFString, 28, nil), kCTForegroundColorFromContextAttributeName as NSAttributedString.Key: true]))
                ctx.setFillColor(CGColor(srgbRed: 0, green: 0, blue: 0, alpha: 1)); ctx.textPosition = CGPoint(x: 12, y: 12); CTLineDraw(line, ctx)
                if let image = ctx.makeImage() {
                    let request = VNRecognizeTextRequest(); request.recognitionLevel = .accurate; request.automaticallyDetectsLanguage = true
                    try? VNImageRequestHandler(cgImage: image).perform([request])
                }
            }
        }
        Task.detached(priority: .userInitiated) { _ = LocalFonts.matchingFaces.count; _ = LocalFonts.opticalSizes.count }
    }

    static let popularFamilies: Set<String> = ["Inter","Roboto","Open Sans","Lato","Montserrat","Poppins","Arial","Helvetica","Helvetica Neue","Calibri","Times New Roman","Georgia","Garamond","Cambria","Verdana","Tahoma","SF Pro","SF Pro Text","SF Pro Display","Avenir","Avenir Next","Futura","Gill Sans","Source Sans Pro","Source Sans 3","Nunito","Raleway","Playfair Display","Merriweather","PT Sans","Noto Sans","DM Sans","Figtree","Manrope","Work Sans","IBM Plex Sans","Barlow","Rubik","Mulish","Karla","Quicksand","Oswald","Lora","EB Garamond","Source Serif Pro","Canva Sans","Glacial Indifference","League Spartan","Century Gothic","Segoe UI","Book Antiqua","Bookman Old Style","Palatino","Optima","Baskerville","Didot","Courier New","Menlo"]

    // MARK: Scan

    /// Renders the page at `scale` pixels per point (upright, as displayed) and runs Vision OCR.
    /// Lines that mostly overlap `exclude` (real, visible text objects) are skipped; those are edited as text objects.
    static func scan(data: Data, pageIndex: Int, scale requested: CGFloat, exclude: [CGRect]) throws -> PDFPageScan {
        guard let document = PDFDocument(data: data), let page = document.page(at: pageIndex), let ref = page.pageRef else { throw CompressionEngine.failure("Cannot read this page for OCR.") }
        let box = page.bounds(for: .mediaBox)
        let rotated = abs(page.rotation) % 180 == 90
        let size = rotated ? CGSize(width: box.height, height: box.width) : box.size
        var scale = max(0.5, min(requested, 8))
        if size.width * size.height * scale * scale > 36_000_000 { scale = sqrt(36_000_000 / max(1, size.width * size.height)) }
        let width = Int((size.width * scale).rounded()), height = Int((size.height * scale).rounded())
        guard width > 8, height > 8 else { throw CompressionEngine.failure("This page is too small for OCR.") }
        var pixels = [UInt8](repeating: 255, count: width * height * 4)
        let userToRaster = page.transform(for: .mediaBox).concatenating(CGAffineTransform(scaleX: scale, y: scale))
        let image: CGImage? = pixels.withUnsafeMutableBytes { raw in
            guard let ctx = CGContext(data: raw.baseAddress, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
            ctx.setFillColor(CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1)); ctx.fill(CGRect(x: 0, y: 0, width: width, height: height))
            ctx.interpolationQuality = .high
            ctx.concatenate(userToRaster)
            ctx.drawPDFPage(ref)
            return ctx.makeImage()
        }
        guard let image else { throw CompressionEngine.failure("Cannot render this page for OCR.") }
        let request = VNRecognizeTextRequest()
        request.recognitionLevel = .accurate
        request.usesLanguageCorrection = true
        request.automaticallyDetectsLanguage = true
        try VNImageRequestHandler(cgImage: image).perform([request])
        let rasterToUser = userToRaster.inverted()
        var lines: [OCRTextLine] = []
        for observation in request.results ?? [] {
            guard let text = observation.topCandidates(1).first?.string.trimmingCharacters(in: .whitespaces), !text.isEmpty else { continue }
            let n = observation.boundingBox
            let raster = CGRect(x: n.minX * CGFloat(width), y: n.minY * CGFloat(height), width: n.width * CGFloat(width), height: n.height * CGFloat(height))
            let user = raster.applying(rasterToUser)
            let area = user.width * user.height
            let covered = exclude.contains(where: { let i = $0.intersection(user); return !i.isNull && i.width * i.height >= area * 0.5 })
            lines.append(OCRTextLine(id: lines.count, text: text, rasterRect: raster, userRect: user, coveredByText: covered))
        }
        let pictures = detectPictures(pixels: pixels, width: width, height: height, lines: lines, rasterToUser: rasterToUser)
        return PDFPageScan(pageIndex: pageIndex, width: width, height: height, pixels: pixels, scale: scale, rasterToUser: rasterToUser, lines: lines, pictures: pictures)
    }

    /// Finds pictures: large, filled regions that differ from the page background, after removing the text lines.
    /// Thin rules, bullets and the text itself are left out.
    static func detectPictures(pixels: [UInt8], width W: Int, height H: Int, lines: [OCRTextLine], rasterToUser: CGAffineTransform) -> [ScanPicture] {
        let f = max(1, max(W, H) / 900)
        let w = W / f, h = H / f
        guard w > 20, h > 20 else { return [] }
        func cell(_ x: Int, _ y: Int) -> (Float, Float, Float) { let o = ((y * f + f / 2) * W + x * f + f / 2) * 4; return (Float(pixels[o]), Float(pixels[o + 1]), Float(pixels[o + 2])) }
        var border: [(Float, Float, Float)] = []
        for x in 0..<w { border.append(cell(x, 0)); border.append(cell(x, h - 1)) }
        for y in 0..<h { border.append(cell(0, y)); border.append(cell(w - 1, y)) }
        func median(_ v: [Float]) -> Float { let s = v.sorted(); return s[s.count / 2] }
        let bg = (median(border.map { $0.0 }), median(border.map { $0.1 }), median(border.map { $0.2 }))
        var mask = [Bool](repeating: false, count: w * h)
        for y in 0..<h { for x in 0..<w {
            let c = cell(x, y)
            mask[y * w + x] = (c.0 - bg.0) * (c.0 - bg.0) + (c.1 - bg.1) * (c.1 - bg.1) + (c.2 - bg.2) * (c.2 - bg.2) > 900
        } }
        for line in lines {
            let r = line.rasterRect.insetBy(dx: -line.rasterRect.height * 0.25, dy: -line.rasterRect.height * 0.35)
            let x0 = max(0, Int(r.minX) / f), x1 = min(w - 1, Int(r.maxX) / f)
            let y0 = max(0, (H - Int(r.maxY)) / f), y1 = min(h - 1, (H - Int(r.minY)) / f)
            guard x1 >= x0, y1 >= y0 else { continue }
            for y in y0...y1 { for x in x0...x1 { mask[y * w + x] = false } }
        }
        func dilate(_ m: [Bool], _ r: Int, _ value: Bool) -> [Bool] {
            var out = m
            for y in 0..<h { for x in 0..<w where m[y * w + x] == value {
                for dy in -r...r { for dx in -r...r { let nx = x + dx, ny = y + dy; if nx >= 0, ny >= 0, nx < w, ny < h { out[ny * w + nx] = value } } }
            } }
            return out
        }
        // Close small gaps (QR modules, photo highlights) so a picture forms one region.
        let closed = dilate(dilate(mask, 2, true), 2, false)
        var seen = [Bool](repeating: false, count: w * h)
        var pictures: [ScanPicture] = []
        for start in 0..<(w * h) where closed[start] && !seen[start] {
            var stack = [start]; seen[start] = true
            var count = 0, minX = w, maxX = 0, minY = h, maxY = 0
            while let i = stack.popLast() {
                count += 1
                let x = i % w, y = i / w
                minX = min(minX, x); maxX = max(maxX, x); minY = min(minY, y); maxY = max(maxY, y)
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let nx = x + dx, ny = y + dy
                    guard nx >= 0, ny >= 0, nx < w, ny < h else { continue }
                    let j = ny * w + nx
                    if closed[j] && !seen[j] { seen[j] = true; stack.append(j) }
                }
            }
            let bw = maxX - minX + 1, bh = maxY - minY + 1
            guard bw >= max(8, w * 3 / 100), bh >= max(8, h * 3 / 100), bw * bh < w * h * 7 / 10, Float(count) / Float(bw * bh) >= 0.25 else { continue }
            let raster = CGRect(x: minX * f, y: H - (maxY + 1) * f, width: bw * f, height: bh * f).insetBy(dx: -CGFloat(f), dy: -CGFloat(f)).intersection(CGRect(x: 0, y: 0, width: W, height: H))
            pictures.append(ScanPicture(id: pictures.count, rasterRect: raster.integral, userRect: raster.integral.applying(rasterToUser)))
        }
        return pictures
    }

    // MARK: Ink analysis

    static func analyze(_ line: OCRTextLine, in scan: PDFPageScan) -> InkAnalysis? {
        let W = scan.width, H = scan.height
        let r = line.rasterRect
        let lineHeight = max(4, Int(r.height.rounded()))
        let padY = max(3, lineHeight * 35 / 100), padX = max(3, lineHeight * 25 / 100)
        let left = Int(r.minX.rounded(.down)), right = Int(r.maxX.rounded(.up))
        let topRow = H - Int(r.maxY.rounded(.up)), bottomRow = H - Int(r.minY.rounded(.down))
        let cx0 = max(0, left - padX), cx1 = min(W, right + padX), cy0 = max(0, topRow - padY), cy1 = min(H, bottomRow + padY)
        let cw = cx1 - cx0, ch = cy1 - cy0
        guard cw > 4, ch > 4 else { return nil }
        let pixels = scan.pixels
        func color(_ x: Int, _ y: Int) -> (Float, Float, Float) { let o = ((cy0 + y) * W + cx0 + x) * 4; return (Float(pixels[o]), Float(pixels[o + 1]), Float(pixels[o + 2])) }
        var border: [(Float, Float, Float)] = []
        for x in 0..<cw { border.append(color(x, 0)); border.append(color(x, ch - 1)) }
        for y in 0..<ch { border.append(color(0, y)); border.append(color(cw - 1, y)) }
        func median(_ values: [Float]) -> Float { let s = values.sorted(); return s[s.count / 2] }
        let background: [Float] = [median(border.map { $0.0 }), median(border.map { $0.1 }), median(border.map { $0.2 })]
        var distance = [Float](repeating: 0, count: cw * ch)
        var maxDistance: Float = 0
        for y in 0..<ch { for x in 0..<cw {
            let c = color(x, y)
            let d = ((c.0 - background[0]) * (c.0 - background[0]) + (c.1 - background[1]) * (c.1 - background[1]) + (c.2 - background[2]) * (c.2 - background[2])).squareRoot()
            distance[y * cw + x] = d; maxDistance = max(maxDistance, d)
        } }
        guard maxDistance > 35 else { return nil }
        var strong: [(Float, Float, Float)] = []
        for y in 0..<ch { for x in 0..<cw where distance[y * cw + x] > maxDistance * 0.75 { strong.append(color(x, y)) } }
        let ink: [Float] = [median(strong.map { $0.0 }), median(strong.map { $0.1 }), median(strong.map { $0.2 })]
        // Coverage is measured on sRGB values, the same space the replacement text is later blended in (font smoothing
        // off), so a face whose ink matches here also looks as heavy as the original once drawn.
        let axis = (ink[0] - background[0], ink[1] - background[1], ink[2] - background[2])
        let axisLength = max(1, axis.0 * axis.0 + axis.1 * axis.1 + axis.2 * axis.2)
        var coverage = [Float](repeating: 0, count: cw * ch)
        for y in 0..<ch { for x in 0..<cw {
            let c = color(x, y)
            let t = ((c.0 - background[0]) * axis.0 + (c.1 - background[1]) * axis.1 + (c.2 - background[2]) * axis.2) / axisLength
            // Pixels far from the background but not along the ink direction (other colours) still count as ink to erase.
            let off = distance[y * cw + x] / max(1, maxDistance)
            coverage[y * cw + x] = min(1, max(0, max(t, off > 0.6 ? off : 0)))
        } }
        // Keep connected letter shapes that touch the recognised line (not rules, neighbours or icons around it).
        let coreX0 = left - cx0, coreX1 = right - cx0
        let coreY0 = topRow - cy0 + lineHeight / 7, coreY1 = bottomRow - cy0 - lineHeight / 7
        var label = [Int32](repeating: 0, count: cw * ch)
        var keep = [Bool](repeating: false, count: cw * ch)
        var next: Int32 = 1
        for start in 0..<(cw * ch) where coverage[start] > 0.3 && label[start] == 0 {
            var stack = [start]; label[start] = next
            var members: [Int] = []; var touches = false
            var minX = Int.max, maxX = Int.min, minY = Int.max, maxY = Int.min
            while let i = stack.popLast() {
                members.append(i)
                let x = i % cw, y = i / cw
                minX = min(minX, x); maxX = max(maxX, x); minY = min(minY, y); maxY = max(maxY, y)
                if x >= coreX0 && x < coreX1 && y >= coreY0 && y < coreY1 { touches = true }
                for dy in -1...1 { for dx in -1...1 where dx != 0 || dy != 0 {
                    let nx = x + dx, ny = y + dy
                    guard nx >= 0, ny >= 0, nx < cw, ny < ch else { continue }
                    let j = ny * cw + nx
                    if coverage[j] > 0.3 && label[j] == 0 { label[j] = next; stack.append(j) }
                } }
            }
            // A long horizontal rule that runs well past the line is decoration, not a letter.
            let ruleLike = maxX - minX > (coreX1 - coreX0) + lineHeight * 2
            // Dots, accents and punctuation are small separate shapes; they belong to the line when centred inside it.
            let small = maxX - minX < lineHeight * 6 / 10 && maxY - minY < lineHeight * 6 / 10
            let midX = (minX + maxX) / 2, midY = (minY + maxY) / 2
            let inside = midX >= coreX0 - 2 && midX < coreX1 + 2 && midY >= topRow - cy0 - 2 && midY < bottomRow - cy0 + 2
            if (touches || (small && inside)) && !ruleLike { for m in members { keep[m] = true } }
            next += 1
        }
        var x0 = cw, y0 = ch, x1 = -1, y1 = -1
        for i in 0..<(cw * ch) where keep[i] { let x = i % cw, y = i / cw; x0 = min(x0, x); x1 = max(x1, x); y0 = min(y0, y); y1 = max(y1, y) }
        guard x1 >= x0, y1 >= y0 else { return nil }
        func dilate(_ mask: [Bool], _ radius: Int) -> [Bool] {
            var out = mask
            for i in 0..<(cw * ch) where mask[i] {
                let x = i % cw, y = i / cw
                for dy in -radius...radius { for dx in -radius...radius {
                    let nx = x + dx, ny = y + dy
                    if nx >= 0, ny >= 0, nx < cw, ny < ch { out[ny * cw + nx] = true }
                } }
            }
            return out
        }
        let halo = dilate(keep, 1)
        // JPEG ringing and antialiasing reach a few pixels past the letters: those faint off-background pixels go too.
        // On flat backgrounds the band is wide and sensitive; on textured ones it stays narrow so texture is kept.
        let spread = border.reduce(Float(0)) { sum, c in sum + abs(c.0 - background[0]) + abs(c.1 - background[1]) + abs(c.2 - background[2]) } / Float(max(1, border.count))
        let flat = spread < 6
        var erase = dilate(keep, 2)
        let near = dilate(keep, flat ? 6 : 3)
        let faint: Float = flat ? 2.5 : 10
        for i in 0..<(cw * ch) where near[i] && !erase[i] && distance[i] > faint { erase[i] = true }
        var ownCoverage = [Float](repeating: 0, count: cw * ch)
        for i in 0..<(cw * ch) where halo[i] { ownCoverage[i] = coverage[i] }
        return InkAnalysis(cropX: cx0, cropRow: cy0, cropW: cw, cropH: ch, coverage: ownCoverage, erase: erase,
                           inkX0: x0, inkY0: y0, inkX1: x1 + 1, inkY1: y1 + 1, background: background, ink: ink)
    }

    // MARK: Font matching

    private static func render(_ font: CTFont, _ text: String, width: Int, height: Int) -> [Float]? {
        guard width > 0, height > 0 else { return nil }
        let line = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: [kCTFontAttributeName as NSAttributedString.Key: font, kCTForegroundColorFromContextAttributeName as NSAttributedString.Key: true]))
        var buffer = [UInt8](repeating: 0, count: width * height)
        let ok: Bool = buffer.withUnsafeMutableBytes { raw in
            guard let ctx = CGContext(data: raw.baseAddress, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue) else { return false }
            let bounds = CTLineGetImageBounds(line, ctx)
            guard bounds.width > 0.5, bounds.height > 0.5 else { return false }
            ctx.setFillColor(gray: 1, alpha: 1)
            ctx.setAllowsFontSmoothing(false); ctx.setShouldSmoothFonts(false)
            ctx.scaleBy(x: CGFloat(width) / bounds.width, y: CGFloat(height) / bounds.height)
            ctx.textPosition = CGPoint(x: -bounds.minX, y: -bounds.minY)
            CTLineDraw(line, ctx)
            return true
        }
        return ok ? buffer.map { Float($0) / 255 } : nil
    }
    /// Ink (sum of coverage) and edge length (sum of coverage gradients, ~ outline length in pixels) of `text`.
    private static func mass(_ font: CTFont, _ text: String, probe: CGContext) -> (ink: Float, edge: Float) {
        let line = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: [kCTFontAttributeName as NSAttributedString.Key: font, kCTForegroundColorFromContextAttributeName as NSAttributedString.Key: true]))
        let bounds = CTLineGetImageBounds(line, probe)
        let width = Int(bounds.width.rounded(.up)) + 4, height = Int(bounds.height.rounded(.up)) + 4
        guard width > 4, height > 4, width * height < 4_000_000 else { return (0, 0) }
        var buffer = [UInt8](repeating: 0, count: width * height)
        buffer.withUnsafeMutableBytes { raw in
            guard let ctx = CGContext(data: raw.baseAddress, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue) else { return }
            ctx.setFillColor(gray: 1, alpha: 1)
            ctx.setAllowsFontSmoothing(false); ctx.setShouldSmoothFonts(false)
            ctx.textPosition = CGPoint(x: 2 - bounds.minX, y: 2 - bounds.minY)
            CTLineDraw(line, ctx)
        }
        var ink: Float = 0, edge: Float = 0
        for y in 0..<(height - 1) { for x in 0..<(width - 1) {
            let v = Float(buffer[y * width + x]), dx = Float(buffer[y * width + x + 1]) - v, dy = Float(buffer[(y + 1) * width + x]) - v
            ink += v / 255; edge += (dx * dx + dy * dy).squareRoot() / 255
        } }
        return (ink, edge)
    }
    private static func blur(_ a: [Float], _ w: Int, _ h: Int) -> [Float] {
        var t = a, o = a
        for y in 0..<h { for x in 0..<w { var s: Float = 0, c: Float = 0; for dx in -1...1 { let nx = x + dx; if nx >= 0 && nx < w { s += a[y * w + nx]; c += 1 } }; t[y * w + x] = s / c } }
        for y in 0..<h { for x in 0..<w { var s: Float = 0, c: Float = 0; for dy in -1...1 { let ny = y + dy; if ny >= 0 && ny < h { s += t[ny * w + x]; c += 1 } }; o[y * w + x] = s / c } }
        return o
    }
    private static func correlation(_ a: [Float], _ b: [Float]) -> Float {
        let n = Float(a.count)
        let ma = a.reduce(0, +) / n, mb = b.reduce(0, +) / n
        var s: Float = 0, sa: Float = 0, sb: Float = 0
        for i in 0..<a.count { let x = a[i] - ma, y = b[i] - mb; s += x * y; sa += x * x; sb += y * y }
        return s / max(1e-6, (sa * sb).squareRoot())
    }

    private struct Piece { let text: String; let map: [Float]; let blurred: [Float]; let width: Int; let height: Int; let mass: Float }

    /// Word pieces of the line: ink segments split at word gaps and aligned to the recognised words by relative width.
    private static func pieces(_ analysis: InkAnalysis, text: String) -> [Piece] {
        let W = analysis.inkX1 - analysis.inkX0, H = analysis.inkY1 - analysis.inkY0
        var line = [Float](repeating: 0, count: W * H)
        for y in 0..<H { for x in 0..<W { line[y * W + x] = analysis.coverage[(analysis.inkY0 + y) * analysis.cropW + analysis.inkX0 + x] } }
        func piece(_ text: String, _ a: Int, _ b: Int) -> Piece? {
            var top = H, bottom = -1
            for y in 0..<H { for x in a..<b where line[y * W + x] > 0.3 { top = min(top, y); bottom = max(bottom, y) } }
            guard bottom >= top, b - a > 1 else { return nil }
            let w = b - a, h = bottom - top + 1
            var map = [Float](repeating: 0, count: w * h)
            for y in 0..<h { for x in 0..<w { map[y * w + x] = line[(top + y) * W + a + x] } }
            return Piece(text: text, map: map, blurred: blur(map, w, h), width: w, height: h, mass: map.reduce(0, +))
        }
        var column = [Float](repeating: 0, count: W)
        for x in 0..<W { var s: Float = 0; for y in 0..<H { s += line[y * W + x] }; column[x] = s }
        var segments: [(Int, Int)] = []
        let gap = max(3, H * 22 / 100)
        var x = 0
        while x < W {
            while x < W && column[x] < 0.15 { x += 1 }
            guard x < W else { break }
            let start = x; var run = 0; var last = x
            while x < W { if column[x] < 0.15 { run += 1; if run >= gap { break } } else { run = 0; last = x }; x += 1 }
            segments.append((start, last + 1))
        }
        let words = text.split(separator: " ").map(String.init)
        guard !words.isEmpty, !segments.isEmpty else { return piece(text, 0, W).map { [$0] } ?? [] }
        let reference = CTFontCreateWithName("Helvetica" as CFString, 100, nil)
        let wordWidths = words.map { CTLineGetTypographicBounds(CTLineCreateWithAttributedString(NSAttributedString(string: $0, attributes: [kCTFontAttributeName as NSAttributedString.Key: reference])), nil, nil, nil) }
        // Monotone partition of `a` into n contiguous groups whose relative widths best follow `target`.
        func partition(_ a: [Double], into n: Int, target: [Double]) -> [Int]? {
            let m = a.count
            guard n > 0, m >= n, m <= 400 else { return nil }
            let total = max(1e-6, a.reduce(0, +)), targetTotal = max(1e-6, target.reduce(0, +))
            var prefix = [0.0]; for v in a { prefix.append(prefix.last! + v) }
            var cost = [[Double]](repeating: [Double](repeating: .infinity, count: m + 1), count: n + 1)
            var back = [[Int]](repeating: [Int](repeating: 0, count: m + 1), count: n + 1)
            cost[0][0] = 0
            for j in 1...n { for i in j...m { for k in (j - 1)..<i where cost[j - 1][k] < .infinity {
                let d = (prefix[i] - prefix[k]) / total - target[j - 1] / targetTotal
                let c = cost[j - 1][k] + d * d
                if c < cost[j][i] { cost[j][i] = c; back[j][i] = k }
            } } }
            var starts: [Int] = []; var i = m
            for j in stride(from: n, to: 0, by: -1) { let k = back[j][i]; starts.insert(k, at: 0); i = k }
            return starts
        }
        var result: [Piece] = []
        if segments.count >= words.count, let starts = partition(segments.map { Double($0.1 - $0.0) }, into: words.count, target: wordWidths) {
            for j in 0..<words.count {
                let a = starts[j], b = j + 1 < starts.count ? starts[j + 1] - 1 : segments.count - 1
                if let p = piece(words[j], segments[a].0, segments[b].1) { result.append(p) }
            }
        } else if let starts = partition(wordWidths, into: segments.count, target: segments.map { Double($0.1 - $0.0) }) {
            for j in 0..<segments.count {
                let a = starts[j], b = j + 1 < starts.count ? starts[j + 1] - 1 : words.count - 1
                if let p = piece(words[a...b].joined(separator: " "), segments[j].0, segments[j].1) { result.append(p) }
            }
        }
        return result.isEmpty ? (piece(text, 0, W).map { [$0] } ?? []) : result
    }

    /// Candidate faces, including the text and display optical sizes of variable fonts.
    private static func candidates(for text: String, inkAspect: CGFloat, family: String?, limit: Int) -> [(FontFace, CGFloat)] {
        let probe = CGContext(data: nil, width: 8, height: 8, bitsPerComponent: 8, bytesPerRow: 8, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: 0)!
        var scored: [(FontFace, Float, Bool)] = []
        let chars = Array(text.filter { !$0.isWhitespace }.utf16)
        for name in LocalFonts.matchingFaces {
            var faces = [FontFace(postScriptName: name)]
            if let range = LocalFonts.opticalSizes[name] { faces = [FontFace(postScriptName: name, opticalSize: range.lowerBound), FontFace(postScriptName: name, opticalSize: range.upperBound)] }
            for face in faces {
                let font = face.ctFont(size: 100)
                var c = chars, glyphs = [CGGlyph](repeating: 0, count: chars.count)
                guard !chars.isEmpty, CTFontGetGlyphsForCharacters(font, &c, &glyphs, chars.count) else { continue }
                let line = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: [kCTFontAttributeName as NSAttributedString.Key: font]))
                let bounds = CTLineGetImageBounds(line, probe)
                guard bounds.height > 1 else { continue }
                let fam = CTFontCopyFamilyName(font) as String
                let penalty = abs(log(Float((bounds.width / bounds.height) / max(0.01, inkAspect))))
                // The document's own family is always considered; popular document families when their width is plausible.
                let preferred = fam == family ? penalty < 0.4 : (popularFamilies.contains(fam) && penalty < 0.15)
                scored.append((face, penalty, preferred))
            }
        }
        scored.sort { $0.1 < $1.1 }
        var chosen: [(FontFace, CGFloat)] = []
        var seen = Set<FontFace>()
        for item in scored where item.2 && seen.insert(item.0).inserted { chosen.append((item.0, CGFloat(item.1))) }
        for item in scored.prefix(limit) where seen.insert(item.0).inserted { chosen.append((item.0, CGFloat(item.1))) }
        return chosen
    }

    /// How one candidate face compares with a line of image text.
    struct Candidate: Sendable {
        let face: FontFace
        let family: String
        let weight: Double
        let italic: Bool
        /// Letter-shape similarity (0...1), width difference, signed log ratio of rendered to original ink, and the
        /// rendered outline length per unit of ink (thin strokes have more outline per ink).
        let shape: Float
        let width: Float
        let ink: Float
        let edge: Float
        var fit: Float { shape - 0.5 * width }
    }

    /// The document's font family, and how many pixels its renderer thickened every stroke edge compared with this
    /// Mac (antialiasing gamma, font smoothing, JPEG). Ink weight is compared after allowing for that darkening, which
    /// matters more for thin strokes than for bold ones.
    struct FamilyEstimate: Sendable {
        let family: String
        let darkening: Float
    }

    private static func evaluate(_ analysis: InkAnalysis, text: String, family: String?, limit: Int) -> (candidates: [Candidate], height: Int, width: Int)? {
        let W = analysis.inkX1 - analysis.inkX0, H = analysis.inkY1 - analysis.inkY0
        guard W > 2, H > 2 else { return nil }
        let pieces = pieces(analysis, text: text)
        guard !pieces.isEmpty else { return nil }
        let probe = CGContext(data: nil, width: 8, height: 8, bitsPerComponent: 8, bytesPerRow: 8, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: 0)!
        var result: [Candidate] = []
        for (face, widthPenalty) in candidates(for: text, inkAspect: CGFloat(W) / CGFloat(H), family: family, limit: limit) {
            let reference = face.ctFont(size: 100)
            let line = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: [kCTFontAttributeName as NSAttributedString.Key: reference]))
            let bounds = CTLineGetImageBounds(line, probe)
            guard bounds.height > 1 else { continue }
            let font = face.ctFont(size: 100 * CGFloat(H) / bounds.height)
            var shape: Float = 0, weight: Float = 0, massOriginal: Float = 0, massCandidate: Float = 0, edges: Float = 0
            var failed = false
            for piece in pieces {
                guard let rendered = render(font, piece.text, width: piece.width, height: piece.height) else { failed = true; break }
                shape += correlation(piece.blurred, blur(rendered, piece.width, piece.height)) * Float(piece.width)
                weight += Float(piece.width)
                massOriginal += piece.mass
                let measured = mass(font, piece.text, probe: probe)
                massCandidate += measured.ink; edges += measured.edge
            }
            guard !failed, weight > 0, massOriginal > 0, massCandidate > 0 else { continue }
            let traits = (CTFontCopyTraits(reference) as? [CFString: Any]) ?? [:]
            let symbolic = (traits[kCTFontSymbolicTrait] as? NSNumber)?.uint32Value ?? 0
            result.append(Candidate(face: face, family: CTFontCopyFamilyName(reference) as String,
                                    weight: (traits[kCTFontWeightTrait] as? NSNumber)?.doubleValue ?? 0,
                                    italic: symbolic & CTFontSymbolicTraits.traitItalic.rawValue != 0,
                                    shape: shape / weight, width: Float(widthPenalty), ink: log(massCandidate / massOriginal), edge: edges / massCandidate))
        }
        return (result, H, W)
    }

    /// Stage 1: the family whose best face has the most similar letter shapes (ink weight is renderer-dependent, so it
    /// is not used here). Stage 2: inside that family, the face that also matches the ink weight after removing the
    /// document's renderer bias.
    private static func choose(_ candidates: [Candidate], family: String?, darkening: Float) -> Candidate? {
        var families: [String: Float] = [:]
        for c in candidates {
            // The document's family was voted over several lines, so one noisy line needs a clear margin to differ.
            let bonus: Float = (c.family == family ? 0.07 : 0) + (popularFamilies.contains(c.family) ? 0.01 : 0)
            families[c.family] = max(families[c.family] ?? -10, c.fit + bonus)
        }
        guard let chosenFamily = families.max(by: { $0.value < $1.value })?.key else { return nil }
        // With strokes thickened by `darkening` pixels per edge, the true face renders lighter here by about
        // darkening × outline-per-ink (log ratio).
        func weightFit(_ c: Candidate) -> Float { c.fit - 0.6 * abs(c.ink + darkening * c.edge) }
        return candidates.filter { $0.family == chosenFamily }.max { weightFit($0) < weightFit($1) }
    }

    /// Detects the font of a line of image text by rendering candidate local faces and comparing letter shapes and ink.
    /// `estimate` (the document's dominant family and renderer bias, when known) guides the choice.
    static func matchFont(_ analysis: InkAnalysis, text: String, scan: PDFPageScan, estimate: FamilyEstimate? = nil, limit: Int = 150) -> InkFontMatch? {
        let trimmed = text.trimmingCharacters(in: .whitespaces)
        guard !trimmed.isEmpty, let evaluated = evaluate(analysis, text: trimmed, family: estimate?.family, limit: limit),
              let best = choose(evaluated.candidates, family: estimate?.family, darkening: estimate?.darkening ?? 0) else { return nil }
        let probe = CGContext(data: nil, width: 8, height: 8, bitsPerComponent: 8, bytesPerRow: 8, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: 0)!
        let face = best.face
        let reference = face.ctFont(size: 100)
        let line = CTLineCreateWithAttributedString(NSAttributedString(string: trimmed, attributes: [kCTFontAttributeName as NSAttributedString.Key: reference]))
        let bounds = CTLineGetImageBounds(line, probe)
        let k = CGFloat(evaluated.height) / bounds.height
        let glyphs = max(1, trimmed.count - 1)
        let tracking = max(-0.15 * 100 * k, min(0.4 * 100 * k, (CGFloat(evaluated.width) - bounds.width * k) / CGFloat(glyphs)))
        let inkBottom = CGFloat(scan.height - (analysis.cropRow + analysis.inkY1))
        return InkFontMatch(face: face, sizePx: 100 * k, trackingPx: tracking, baselineY: inkBottom - bounds.minY * k,
                            inkLeft: CGFloat(analysis.cropX + analysis.inkX0), inkRight: CGFloat(analysis.cropX + analysis.inkX1), score: best.fit)
    }

    /// The family most of the page is set in, voted by letter shapes over the longest lines, and the renderer's ink
    /// bias measured on them. The longest lines of a document are body text, which is set in the regular weight.
    static func dominantFamily(_ scan: PDFPageScan, sample: Int = 5) -> FamilyEstimate? {
        let lines = scan.lines.filter { $0.text.count >= 6 && !$0.coveredByText }.sorted { $0.text.count > $1.text.count }.prefix(sample)
        var evaluations: [[Candidate]] = []
        var votes: [String: Float] = [:]
        for line in lines {
            guard let analysis = analyze(line, in: scan), let evaluated = evaluate(analysis, text: line.text.trimmingCharacters(in: .whitespaces), family: nil, limit: 120) else { continue }
            var best: [String: Float] = [:]
            for c in evaluated.candidates { best[c.family] = max(best[c.family] ?? -10, c.fit + (popularFamilies.contains(c.family) ? 0.01 : 0)) }
            if let top = best.max(by: { $0.value < $1.value }) { votes[top.key, default: 0] += max(0.1, top.value) }
            evaluations.append(evaluated.candidates)
        }
        guard let family = votes.max(by: { $0.value < $1.value })?.key else { return nil }
        var darkenings: [Float] = []
        for candidates in evaluations {
            let regular = candidates.filter { $0.family == family && !$0.italic }
            guard let lightest = regular.map({ abs($0.weight) }).min(),
                  let face = regular.filter({ abs(abs($0.weight) - lightest) < 0.01 }).max(by: { $0.fit < $1.fit }), face.edge > 0 else { continue }
            darkenings.append(-face.ink / face.edge)
        }
        let darkening = darkenings.isEmpty ? 0 : darkenings.sorted()[darkenings.count / 2]
        return FamilyEstimate(family: family, darkening: max(-1, min(1.5, darkening)))
    }

    // MARK: Patches

    struct Patch { let data: Data; let matrix: CGAffineTransform; let clear: CGRect }

    private static func line(_ text: String, font: CTFont, tracking: CGFloat, color: CGColor?) -> CTLine {
        var attributes: [NSAttributedString.Key: Any] = [kCTFontAttributeName as NSAttributedString.Key: font, kCTKernAttributeName as NSAttributedString.Key: tracking]
        if let color { attributes[kCTForegroundColorAttributeName as NSAttributedString.Key] = color } else { attributes[kCTForegroundColorFromContextAttributeName as NSAttributedString.Key] = true }
        return CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: attributes))
    }

    /// Repairs the pixels of an image text line and draws `text` into them. The result is placed over the page as a patch
    /// that matches the image's resolution, with invisible real text on top for search and selection.
    static func imagePatch(scan: PDFPageScan, analysis: InkAnalysis, match: InkFontMatch, text: String, face: FontFace, sizePt: CGFloat, color: NSColor, trackingPt: CGFloat, alignment: Int, underline: Bool = false, strike: Bool = false, offset: CGPoint = .zero) throws -> Patch {
        let s = scan.scale, W = scan.width, H = scan.height
        let sizePx = sizePt * s, trackingPx = trackingPt * s
        let font = face.ctFont(size: sizePx)
        let rgb = color.usingColorSpace(.sRGB) ?? .black
        let cgColor = CGColor(srgbRed: rgb.redComponent, green: rgb.greenComponent, blue: rgb.blueComponent, alpha: rgb.alphaComponent)
        let textLine = line(text, font: font, tracking: trackingPx, color: cgColor)
        let probe = CGContext(data: nil, width: 8, height: 8, bitsPerComponent: 8, bytesPerRow: 32, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        let ink = CTLineGetImageBounds(textLine, probe)
        let originX: CGFloat
        switch alignment {
        case 1: originX = (match.inkLeft + match.inkRight) / 2 - (ink.minX + ink.width / 2)
        case 2: originX = match.inkRight - ink.maxX
        default: originX = match.inkLeft - ink.minX
        }
        // `offset` is a move in PDF user space; convert it to raster pixels (handles rotated pages).
        let toRaster = scan.rasterToUser.inverted()
        let origin = CGPoint(x: originX + offset.x * toRaster.a + offset.y * toRaster.c, y: match.baselineY + offset.x * toRaster.b + offset.y * toRaster.d)
        let bars = FontFace.decorations(font: font, line: textLine, origin: origin, underline: underline, strike: strike)
        let newInk = bars.reduce(ink.offsetBy(dx: origin.x, dy: origin.y)) { $0.union($1) }.insetBy(dx: -3, dy: -3)
        let crop = CGRect(x: analysis.cropX, y: H - analysis.cropRow - analysis.cropH, width: analysis.cropW, height: analysis.cropH)
        let area = crop.union(newInk.isEmpty ? crop : newInk).intersection(CGRect(x: 0, y: 0, width: W, height: H))
        let px0 = Int(area.minX.rounded(.down)), px1 = Int(area.maxX.rounded(.up))
        let yBottom = Int(area.minY.rounded(.down)), yTop = Int(area.maxY.rounded(.up))
        let pw = px1 - px0, ph = yTop - yBottom
        guard pw > 0, ph > 0, pw * ph <= 30_000_000 else { throw CompressionEngine.failure("This line is too large to edit.") }
        let rowTop = H - yTop
        var patch = [UInt8](repeating: 255, count: pw * ph * 4)
        for row in 0..<ph { let src = ((rowTop + row) * W + px0) * 4; for i in 0..<(pw * 4) { patch[row * pw * 4 + i] = scan.pixels[src + i] } }
        // Repaint the old letters with the background around them: per pixel, the mean of a horizontal and a vertical
        // interpolation between the nearest untouched pixels, so flat colours, gradients and soft shadows continue.
        let ox = analysis.cropX - px0, oy = analysis.cropRow - rowTop
        let cw = analysis.cropW, ch = analysis.cropH
        func at(_ x: Int, _ y: Int) -> Int { ((oy + y) * pw + ox + x) * 4 }
        var horizontal = [Float](repeating: 0, count: cw * ch * 3), vertical = horizontal
        let fallback = analysis.background
        for y in 0..<ch {
            var x = 0
            while x < cw {
                guard analysis.erase[y * cw + x] else { x += 1; continue }
                let start = x; while x < cw && analysis.erase[y * cw + x] { x += 1 }
                let a = start - 1, b = x
                for c in 0..<3 {
                    let left = a >= 0 ? Float(patch[at(a, y) + c]) : (b < cw ? Float(patch[at(b, y) + c]) : fallback[c])
                    let right = b < cw ? Float(patch[at(b, y) + c]) : left
                    for i in start..<x { let t = Float(i - a) / Float(b - a); horizontal[(y * cw + i) * 3 + c] = left + (right - left) * t }
                }
            }
        }
        for x in 0..<cw {
            var y = 0
            while y < ch {
                guard analysis.erase[y * cw + x] else { y += 1; continue }
                let start = y; while y < ch && analysis.erase[y * cw + x] { y += 1 }
                let a = start - 1, b = y
                for c in 0..<3 {
                    let top = a >= 0 ? Float(patch[at(x, a) + c]) : (b < ch ? Float(patch[at(x, b) + c]) : fallback[c])
                    let bottom = b < ch ? Float(patch[at(x, b) + c]) : top
                    for i in start..<y { let t = Float(i - a) / Float(b - a); vertical[(i * cw + x) * 3 + c] = top + (bottom - top) * t }
                }
            }
        }
        for i in 0..<(cw * ch) where analysis.erase[i] {
            let p = at(i % cw, i / cw)
            for c in 0..<3 { patch[p + c] = UInt8(max(0, min(255, ((horizontal[i * 3 + c] + vertical[i * 3 + c]) / 2).rounded()))) }
            patch[p + 3] = 255
        }
        let sRGB = CGColorSpace(name: CGColorSpace.sRGB)!
        let image: CGImage? = patch.withUnsafeMutableBytes { raw in
            guard let ctx = CGContext(data: raw.baseAddress, width: pw, height: ph, bitsPerComponent: 8, bytesPerRow: pw * 4, space: sRGB, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
            ctx.setShouldAntialias(true); ctx.setAllowsFontSmoothing(false); ctx.setShouldSmoothFonts(false)
            ctx.setShouldSubpixelPositionFonts(true); ctx.setAllowsFontSubpixelPositioning(true)
            ctx.textPosition = CGPoint(x: origin.x - CGFloat(px0), y: origin.y - CGFloat(yBottom))
            CTLineDraw(textLine, ctx)
            if !bars.isEmpty { ctx.setFillColor(cgColor); for bar in bars { ctx.fill(bar.offsetBy(dx: -CGFloat(px0), dy: -CGFloat(yBottom))) } }
            guard let drawn = ctx.makeImage() else { return nil }
            return CGImage(width: drawn.width, height: drawn.height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: drawn.bytesPerRow, space: sRGB, bitmapInfo: drawn.bitmapInfo, provider: drawn.dataProvider!, decode: nil, shouldInterpolate: true, intent: .defaultIntent)
        }
        guard let image else { throw CompressionEngine.failure("Cannot prepare the edited line.") }
        let data = NSMutableData()
        var box = CGRect(x: 0, y: 0, width: CGFloat(pw) / s, height: CGFloat(ph) / s)
        guard let consumer = CGDataConsumer(data: data), let pdf = CGContext(consumer: consumer, mediaBox: &box, nil) else { throw CompressionEngine.failure("Cannot prepare the edited line.") }
        pdf.beginPDFPage(nil)
        pdf.interpolationQuality = .high
        pdf.draw(image, in: box)
        // Invisible text for search, selection and copy.
        let searchable = PDFInkText.line(text, font: face.ctFont(size: sizePt), tracking: trackingPt, color: nil)
        pdf.setTextDrawingMode(.invisible)
        pdf.textPosition = CGPoint(x: (origin.x - CGFloat(px0)) / s, y: (origin.y - CGFloat(yBottom)) / s)
        CTLineDraw(searchable, pdf)
        pdf.endPDFPage(); pdf.closePDF()
        let matrix = CGAffineTransform(a: s, b: 0, c: 0, d: s, tx: CGFloat(px0), ty: CGFloat(yBottom)).concatenating(scan.rasterToUser)
        return Patch(data: data as Data, matrix: matrix, clear: crop.applying(scan.rasterToUser))
    }

    /// The pixels of a picture found in a scan, as an image (drag preview).
    static func pictureImage(scan: PDFPageScan, picture: ScanPicture) -> CGImage? {
        let r = picture.rasterRect.integral.intersection(CGRect(x: 0, y: 0, width: scan.width, height: scan.height))
        let w = Int(r.width), h = Int(r.height)
        guard w > 0, h > 0 else { return nil }
        var crop = [UInt8](repeating: 255, count: w * h * 4)
        let top = scan.height - Int(r.maxY)
        for row in 0..<h { let src = ((top + row) * scan.width + Int(r.minX)) * 4; crop.replaceSubrange(row * w * 4..<(row + 1) * w * 4, with: scan.pixels[src..<(src + w * 4)]) }
        guard let provider = CGDataProvider(data: Data(crop) as CFData) else { return nil }
        return CGImage(width: w, height: h, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: w * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue), provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent)
    }

    /// Moves, removes or replaces a picture found in a scan: page 1 repaints the picture's area with the background around
    /// it; page 2 (when moving or replacing) draws the picture, or `replacement`, at `target` (user space).
    static func picturePatches(scan: PDFPageScan, picture: ScanPicture, target: CGRect?, replacement: CGImage?) throws -> (data: Data, matrices: [CGAffineTransform]) {
        let s = scan.scale, W = scan.width, H = scan.height
        let r = picture.rasterRect.integral.intersection(CGRect(x: 0, y: 0, width: W, height: H))
        let margin = 4
        let ex0 = max(0, Int(r.minX) - margin), ex1 = min(W, Int(r.maxX) + margin)
        let eyB = max(0, Int(r.minY) - margin), eyT = min(H, Int(r.maxY) + margin)
        let ew = ex1 - ex0, eh = eyT - eyB
        guard ew > 2, eh > 2 else { throw CompressionEngine.failure("This picture is too small to edit.") }
        let rowTop = H - eyT
        var area = [UInt8](repeating: 255, count: ew * eh * 4)
        for row in 0..<eh { let src = ((rowTop + row) * W + ex0) * 4; for i in 0..<(ew * 4) { area[row * ew * 4 + i] = scan.pixels[src + i] } }
        // Inner rectangle (memory coordinates inside `area`) to repaint from the ring of pixels around it.
        let ix0 = Int(r.minX) - ex0, ix1 = Int(r.maxX) - ex0
        let iy0 = (H - Int(r.maxY)) - rowTop, iy1 = (H - Int(r.minY)) - rowTop
        func px(_ x: Int, _ y: Int, _ c: Int) -> Float { Float(area[(y * ew + x) * 4 + c]) }
        var filled = area
        for y in max(0, iy0)..<min(eh, iy1) { for x in max(0, ix0)..<min(ew, ix1) {
            let left = max(0, ix0 - 2), right = min(ew - 1, ix1 + 1), top = max(0, iy0 - 2), bottom = min(eh - 1, iy1 + 1)
            let tx = Float(x - left) / Float(max(1, right - left)), ty = Float(y - top) / Float(max(1, bottom - top))
            for c in 0..<3 {
                let horizontal = px(left, y, c) + (px(right, y, c) - px(left, y, c)) * tx
                let vertical = px(x, top, c) + (px(x, bottom, c) - px(x, top, c)) * ty
                filled[(y * ew + x) * 4 + c] = UInt8(max(0, min(255, ((horizontal + vertical) / 2).rounded())))
            }
            filled[(y * ew + x) * 4 + 3] = 255
        } }
        let sRGB = CGColorSpace(name: CGColorSpace.sRGB)!
        func image(_ bytes: [UInt8], _ width: Int, _ height: Int) -> CGImage? {
            guard let provider = CGDataProvider(data: Data(bytes) as CFData) else { return nil }
            return CGImage(width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: width * 4, space: sRGB, bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue), provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent)
        }
        guard let erased = image(filled, ew, eh) else { throw CompressionEngine.failure("Cannot prepare the picture edit.") }
        var pictureImage = replacement
        if pictureImage == nil && target != nil {
            var crop = [UInt8](repeating: 255, count: Int(r.width) * Int(r.height) * 4)
            let cw = Int(r.width), ch = Int(r.height), cTop = H - Int(r.maxY)
            for row in 0..<ch { let src = ((cTop + row) * W + Int(r.minX)) * 4; for i in 0..<(cw * 4) { crop[row * cw * 4 + i] = scan.pixels[src + i] } }
            pictureImage = image(crop, cw, ch)
        }
        let data = NSMutableData()
        guard let consumer = CGDataConsumer(data: data), let pdf = CGContext(consumer: consumer, mediaBox: nil, nil) else { throw CompressionEngine.failure("Cannot prepare the picture edit.") }
        var matrices: [CGAffineTransform] = []
        var page1 = CGRect(x: 0, y: 0, width: CGFloat(ew) / s, height: CGFloat(eh) / s)
        pdf.beginPage(mediaBox: &page1); pdf.interpolationQuality = .high; pdf.draw(erased, in: page1); pdf.endPage()
        matrices.append(CGAffineTransform(a: s, b: 0, c: 0, d: s, tx: CGFloat(ex0), ty: CGFloat(eyB)).concatenating(scan.rasterToUser))
        if let pictureImage {
            let toRaster = scan.rasterToUser.inverted()
            let place = (target ?? picture.userRect).applying(toRaster)
            var page2 = CGRect(x: 0, y: 0, width: place.width / s, height: place.height / s)
            pdf.beginPage(mediaBox: &page2); pdf.interpolationQuality = .high
            var drawRect = page2
            if replacement != nil {
                // Fit a replacement inside the picture's box, keeping its proportions.
                let k = min(page2.width / CGFloat(pictureImage.width), page2.height / CGFloat(pictureImage.height))
                let size = CGSize(width: CGFloat(pictureImage.width) * k, height: CGFloat(pictureImage.height) * k)
                drawRect = CGRect(x: (page2.width - size.width) / 2, y: (page2.height - size.height) / 2, width: size.width, height: size.height)
            }
            pdf.draw(pictureImage, in: drawRect); pdf.endPage()
            matrices.append(CGAffineTransform(a: s, b: 0, c: 0, d: s, tx: place.minX, ty: place.minY).concatenating(scan.rasterToUser))
        }
        pdf.closePDF()
        return (data as Data, matrices)
    }

    /// Real, selectable text drawn with a local font, to replace a PDF text object whose own font cannot draw the new text.
    /// `origin` is where the baseline starts inside the patch, in points.
    static func textPatch(text: String, face: FontFace, size: CGFloat, color: NSColor, tracking: CGFloat, underline: Bool = false, strike: Bool = false) throws -> (data: Data, origin: CGPoint) {
        let rgb = color.usingColorSpace(.sRGB) ?? .black
        let cgColor = CGColor(srgbRed: rgb.redComponent, green: rgb.greenComponent, blue: rgb.blueComponent, alpha: rgb.alphaComponent)
        let textLine = line(text, font: face.ctFont(size: size), tracking: tracking, color: cgColor)
        var ascent: CGFloat = 0, descent: CGFloat = 0, leading: CGFloat = 0
        let width = CTLineGetTypographicBounds(textLine, &ascent, &descent, &leading)
        let margin = max(2, size * 0.3)
        var box = CGRect(x: 0, y: 0, width: max(1, CGFloat(width) + abs(tracking) * CGFloat(text.count) + margin * 2), height: ascent + descent + margin * 2)
        let data = NSMutableData()
        guard let consumer = CGDataConsumer(data: data), let pdf = CGContext(consumer: consumer, mediaBox: &box, nil) else { throw CompressionEngine.failure("Cannot prepare the replacement text.") }
        let origin = CGPoint(x: margin, y: margin + descent)
        pdf.beginPDFPage(nil)
        pdf.textPosition = origin
        CTLineDraw(textLine, pdf)
        let bars = FontFace.decorations(font: face.ctFont(size: size), line: textLine, origin: origin, underline: underline, strike: strike)
        if !bars.isEmpty { pdf.setFillColor(cgColor); bars.forEach { pdf.fill($0) } }
        pdf.endPDFPage(); pdf.closePDF()
        return (data as Data, origin)
    }

    /// Bars only (underline or strikethrough added to text that kept its PDF font), as a patch in page space.
    static func barsPatch(_ rects: [CGRect], color: NSColor) throws -> (data: Data, origin: CGPoint) {
        var union: CGRect?
        for rect in rects { union = union.map { $0.union(rect) } ?? rect }
        guard let all = union, all.width > 0, all.height > 0 else { throw CompressionEngine.failure("Nothing to draw.") }
        let rgb = color.usingColorSpace(.sRGB) ?? .black
        var box = CGRect(origin: .zero, size: all.size)
        let data = NSMutableData()
        guard let consumer = CGDataConsumer(data: data), let pdf = CGContext(consumer: consumer, mediaBox: &box, nil) else { throw CompressionEngine.failure("Cannot prepare the line.") }
        pdf.beginPDFPage(nil)
        pdf.setFillColor(CGColor(srgbRed: rgb.redComponent, green: rgb.greenComponent, blue: rgb.blueComponent, alpha: rgb.alphaComponent))
        for rect in rects { pdf.fill(rect.offsetBy(dx: -all.minX, dy: -all.minY)) }
        pdf.endPDFPage(); pdf.closePDF()
        return (data as Data, all.origin)
    }
}
