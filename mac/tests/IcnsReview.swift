import AppKit
import ImageIO

// Image Converter with Mac icons: .icns in (largest picture) and out (full icon set).
@main struct IcnsReview {
 @MainActor static func main() throws {
  _ = NSApplication.shared
  let root = FileManager.default.temporaryDirectory.appendingPathComponent("IcnsReview-" + UUID().uuidString)
  try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
  defer { try? FileManager.default.removeItem(at: root) }
  // The user's icon is copied first; the original is only read.
  let electron = root.appendingPathComponent("electron.icns")
  try FileManager.default.copyItem(at: URL(fileURLWithPath: CommandLine.arguments[1]), to: electron)
  let big = try ConverterEngine.decode(electron, edge: 0)
  precondition(big.width == 1024 && big.height == 1024, "largest picture \(big.width)x\(big.height)")
  let (png, ext) = try ConverterEngine.convert(electron, format: "PNG", quality: 0.9, edge: 0)
  precondition(ext == "png" && NSImage(data: png)?.representations.first?.pixelsWide == 1024)
  print("PASS electron.icns converts to a 1024 px PNG")
  // A wide transparent picture becomes a full Mac icon.
  let wide = root.appendingPathComponent("wide.png")
  let ctx = CGContext(data: nil, width: 800, height: 400, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  ctx.setFillColor(CGColor(red: 1, green: 0, blue: 0, alpha: 0.6)); ctx.fill(CGRect(x: 0, y: 0, width: 800, height: 400))
  try NSBitmapImageRep(cgImage: ctx.makeImage()!).representation(using: .png, properties: [:])!.write(to: wide)
  precondition(ConverterEngine.outputNames.contains("ICNS"), "ICNS output listed")
  let (icns, icnsExt) = try ConverterEngine.convert(wide, format: "ICNS", quality: 0.9, edge: 0)
  precondition(icnsExt == "icns" && icns.prefix(4) == Data("icns".utf8))
  let made = root.appendingPathComponent("made.icns"); try icns.write(to: made)
  let src = CGImageSourceCreateWithURL(made as CFURL, nil)!
  let sizes = (0..<CGImageSourceGetCount(src)).compactMap { (CGImageSourceCopyPropertiesAtIndex(src, $0, nil) as? [CFString: Any])?[kCGImagePropertyPixelWidth] as? Int }
  precondition(Set(sizes).isSuperset(of: [16, 32, 64, 128, 256, 512, 1024]), "sizes \(sizes)")
  let back = try ConverterEngine.decode(made, edge: 0)
  precondition(back.width == 1024 && back.height == 1024 && back.alphaInfo != .none)
  print("PASS a PNG becomes a full Mac icon (\(sizes.sorted()))")
  // Animated files are still skipped.
  let gif = root.appendingPathComponent("anim.gif")
  let dest = CGImageDestinationCreateWithURL(gif as CFURL, "com.compuserve.gif" as CFString, 2, nil)!
  CGImageDestinationAddImage(dest, ctx.makeImage()!, nil); CGImageDestinationAddImage(dest, ctx.makeImage()!, nil); _ = CGImageDestinationFinalize(dest)
  do { _ = try ConverterEngine.decode(gif, edge: 0); preconditionFailure("animated GIF accepted") } catch { print("PASS animated GIF still skipped") }
 }
}
