import Foundation
import AVFoundation
import ImageIO

@main struct GIFEngineTests {
    static func main() async throws {
        let root = URL(fileURLWithPath: CommandLine.arguments[1])
        let input = root.appendingPathComponent("WizLab sample.mp4")
        let original = try Data(contentsOf: input)
        let video = try await GIFEngine.inspect(input)
        precondition(video.width == 320 && video.height == 180)
        precondition(abs(video.duration - 3) < 0.05)
        var spec = GIFSettings(start: 0.7, end: 2.1, maxEdge: 160, fps: 15, loop: true)
        let output = try await GIFEngine.render(video, settings: spec, directory: root) { _ in }
        let gif = CGImageSourceCreateWithURL(output.url as CFURL, nil)!
        precondition(CGImageSourceGetCount(gif) == 21, "Wrong frame count")
        precondition(output.width == 160 && output.height == 90, "Aspect ratio changed")
        let props = CGImageSourceCopyProperties(gif, nil)! as NSDictionary
        let global = props[kCGImagePropertyGIFDictionary] as! NSDictionary
        precondition(global[kCGImagePropertyGIFLoopCount] as? Int == 0, "Loop missing")
        var duration = 0.0
        for index in 0..<21 {
            let frame = CGImageSourceCopyPropertiesAtIndex(gif, index, nil)! as NSDictionary
            let settings = frame[kCGImagePropertyGIFDictionary] as! NSDictionary
            duration += (settings[kCGImagePropertyGIFUnclampedDelayTime] ?? settings[kCGImagePropertyGIFDelayTime]) as! Double
        }
        precondition(abs(duration - 1.4) < 0.015, "Frame timing changed")
        let first = CGImageSourceCreateImageAtIndex(gif, 0, nil)!, last = CGImageSourceCreateImageAtIndex(gif, 20, nil)!
        let firstData = first.dataProvider!.data! as Data, lastData = last.dataProvider!.data! as Data
        precondition(firstData != lastData, "GIF does not animate")
        spec = GIFSettings(start: 2, end: 3, maxEdge: 640, fps: 10, loop: false)
        let once = try await GIFEngine.render(video, settings: spec, directory: root) { _ in }
        precondition(once.width == 320 && once.height == 180, "Small video upscaled")
        let onceSource = CGImageSourceCreateWithURL(once.url as CFURL, nil)!
        let onceProps = CGImageSourceCopyProperties(onceSource, nil)! as NSDictionary
        let onceGIF = onceProps[kCGImagePropertyGIFDictionary] as? NSDictionary
        precondition(onceGIF?[kCGImagePropertyGIFLoopCount] as? Int == 1, "Once GIF repeats")
        let onceData = try Data(contentsOf: once.url)
        precondition(onceData.range(of: Data("NETSCAPE2.0".utf8)) == nil, "Once GIF has a repeat extension")
        // A red->blue fixture proves the requested start time is used.
        let colors = try await GIFEngine.inspect(root.appendingPathComponent("trim.mov"))
        let blue = try await GIFEngine.render(colors, settings: GIFSettings(start: 1.2, end: 1.8, maxEdge: 160, fps: 10), directory: root) { _ in }
        let blueSource = CGImageSourceCreateWithURL(blue.url as CFURL, nil)!
        let blueImage = CGImageSourceCreateImageAtIndex(blueSource, 0, nil)!
        var pixel = [UInt8](repeating: 0, count: 4)
        pixel.withUnsafeMutableBytes { bytes in
            let c = CGContext(data: bytes.baseAddress, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
            c.draw(blueImage, in: CGRect(x: 0, y: 0, width: 1, height: 1))
        }
        precondition(pixel[2] > 200 && pixel[0] < 50, "Trim starts at wrong time")
        var invalid = spec; invalid.end = video.duration + 1
        do { _ = try await GIFEngine.render(video, settings: invalid, directory: root) { _ in }; fatalError("Invalid trim accepted") } catch {}
        invalid = spec; invalid.start = .nan
        do { _ = try await GIFEngine.render(video, settings: invalid, directory: root) { _ in }; fatalError("NaN accepted") } catch {}
        let bad = root.appendingPathComponent("bad.mp4"); try Data("broken".utf8).write(to: bad)
        do { _ = try await GIFEngine.inspect(bad); fatalError("Corrupt file accepted") } catch {}
        let cancelled = Task { try await GIFEngine.render(video, settings: spec, directory: root.appendingPathComponent("cancelled")) { _ in } }
        cancelled.cancel()
        do { _ = try await cancelled.value; fatalError("Cancelled render completed") } catch is CancellationError {}
        precondition(!FileManager.default.fileExists(atPath: root.appendingPathComponent("cancelled").path), "Cancellation leaked temporary files")
        let after = try Data(contentsOf: input)
        precondition(original == after, "Source video changed")
        print("PASS: GIF frame count, timing, animation, dimensions, no upscaling, trim content, loop/once, invalid files/ranges, cancellation, original preservation")
        print("Preview artifact: \(output.url.path) (\(output.bytes) bytes)")
    }
}
