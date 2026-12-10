import Foundation
import AVFoundation
import ImageIO
import UniformTypeIdentifiers

struct GIFVideoInfo: Sendable {
    let url: URL
    let duration: Double
    let width: Int
    let height: Int
    /// Where the picture really is: phone videos often start the video a little after the audio (e.g. 0.19 s).
    var videoStart = 0.0
    var videoEnd = Double.infinity
    /// The file the user chose, when `url` is a temporary MP4 made from it (MKV, WebM and others macOS cannot play).
    var original: URL?
    var source: URL { original ?? url }
}

struct GIFSettings: Equatable, Sendable {
    var start = 0.0
    var end = 5.0
    var maxEdge = 480
    var fps = 15
    var loop = true
    var duration: Double { end - start }
}

struct GIFArtifact: Sendable {
    let url: URL
    let bytes: Int
    let width: Int
    let height: Int
    let frames: Int
    let settings: GIFSettings
}

enum GIFEngine {
    static func failure(_ text: String) -> NSError {
        NSError(domain: "WizLab.GIF", code: 1, userInfo: [NSLocalizedDescriptionKey: text])
    }

    static func inspect(_ url: URL) async throws -> GIFVideoInfo {
        guard url.isFileURL else { throw failure("Choose a video saved on your Mac.") }
        let asset = AVURLAsset(url: url)
        let duration = try await asset.load(.duration).seconds
        guard duration.isFinite, duration >= 0.1,
              let track = try await asset.loadTracks(withMediaType: .video).first else {
            throw failure("This file has no readable video. Try an MP4 or MOV file.")
        }
        let size = try await track.load(.naturalSize)
        let transform = try await track.load(.preferredTransform)
        let bounds = CGRect(origin: .zero, size: size).applying(transform)
        guard bounds.width.isFinite, bounds.height.isFinite, bounds.width > 0, bounds.height > 0 else {
            throw failure("The video dimensions could not be read.")
        }
        var info = GIFVideoInfo(url: url, duration: duration, width: Int(abs(bounds.width)), height: Int(abs(bounds.height)))
        // Empty edits (a gap before the first picture) hold no frames: the picture runs from the first real segment.
        if let segments = try? await track.load(.segments) {
            let filled = segments.filter { !$0.isEmpty }.map { $0.timeMapping.target }
            if let first = filled.first, let last = filled.last, first.start.seconds.isFinite, last.end.seconds.isFinite, last.end.seconds > first.start.seconds {
                info.videoStart = max(0, first.start.seconds)
                info.videoEnd = last.end.seconds
            }
        }
        return info
    }

    /// Some files open in macOS but their pictures cannot be decoded (old AVI, MPEG-4 Part 2…): one frame is tried.
    static func canDecode(_ info: GIFVideoInfo) async -> Bool {
        let generator = AVAssetImageGenerator(asset: AVURLAsset(url: info.url))
        generator.maximumSize = CGSize(width: 160, height: 160)
        generator.requestedTimeToleranceBefore = CMTime(seconds: 0.25, preferredTimescale: 600)
        generator.requestedTimeToleranceAfter = CMTime(seconds: 0.25, preferredTimescale: 600)
        let time = min(info.videoStart + 0.05, max(info.videoStart, info.duration / 2))
        return (try? await generator.image(at: CMTime(seconds: time, preferredTimescale: 600))) != nil
    }

    /// ffmpeg from Homebrew (the same one Media Downloader uses), when installed.
    static var ffmpeg: String? { ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg"].first { FileManager.default.isExecutableFile(atPath: $0) } }

    /// A video macOS cannot open (MKV, WebM, AVI…) becomes a temporary H.264 MP4 (picture only, up to 1920 px,
    /// rotation applied) so it can be previewed and turned into a GIF. The original file is only read.
    static func prepare(_ url: URL, into directory: URL) async throws -> URL {
        guard let ffmpeg else { throw failure("MKV, WebM and similar videos need ffmpeg (Homebrew), which Media Downloader also uses. Install it, or choose an MP4 or MOV.") }
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let output = directory.appendingPathComponent("prepared-" + UUID().uuidString).appendingPathExtension("mp4")
        let scale = "scale='if(gte(iw,ih),min(1920,iw),-2)':'if(gte(iw,ih),-2,min(1920,ih))'"
        func run(_ codec: [String]) async throws -> Bool {
            let process = Process()
            process.executableURL = URL(fileURLWithPath: ffmpeg)
            process.arguments = ["-nostdin", "-hide_banner", "-loglevel", "error", "-y", "-i", url.path, "-map", "0:v:0", "-an", "-sn", "-dn",
                                 "-vf", scale + ",format=yuv420p"] + codec + ["-movflags", "+faststart", output.path]
            process.standardOutput = FileHandle.nullDevice; process.standardError = FileHandle.nullDevice
            return try await withTaskCancellationHandler {
                try await withCheckedThrowingContinuation { (done: CheckedContinuation<Bool, Error>) in
                    process.terminationHandler = { done.resume(returning: $0.terminationStatus == 0) }
                    do { try process.run() } catch { process.terminationHandler = nil; done.resume(throwing: error) }
                }
            } onCancel: { process.terminate() }
        }
        // Fast hardware encoding first; the software encoder if the Mac's encoder refuses the picture.
        var ok = try await run(["-c:v", "h264_videotoolbox", "-b:v", "16M"])
        try Task.checkCancellation()
        if !ok { ok = try await run(["-c:v", "libx264", "-preset", "veryfast", "-crf", "18"]) }
        try Task.checkCancellation()
        guard ok, (try? output.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0 > 0 else {
            try? FileManager.default.removeItem(at: output)
            throw failure("This video could not be read, even with ffmpeg. It may be damaged.")
        }
        return output
    }

    static func render(_ info: GIFVideoInfo, settings: GIFSettings, directory: URL,
                       progress: @escaping @Sendable (Double) async -> Void) async throws -> GIFArtifact {
        try Task.checkCancellation()
        guard settings.start.isFinite, settings.end.isFinite, settings.start >= 0,
              settings.end <= info.duration + 0.001, settings.duration >= 0.1,
              settings.duration <= 30.001, (5...24).contains(settings.fps),
              (160...960).contains(settings.maxEdge) else {
            throw failure("Choose a clip between 0.1 and 30 seconds, up to 960 px and 24 FPS.")
        }
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let output = directory.appendingPathComponent(UUID().uuidString).appendingPathExtension("gif")
        var succeeded = false
        defer { if !succeeded { try? FileManager.default.removeItem(at: output) } }
        let count = max(1, Int((settings.duration * Double(settings.fps)).rounded()))
        guard let destination = CGImageDestinationCreateWithURL(output as CFURL, UTType.gif.identifier as CFString, count, nil) else {
            throw failure("Could not create the GIF preview.")
        }
        // Omitting the loop extension means play once; zero means loop forever.
        if settings.loop {
            CGImageDestinationSetProperties(destination, [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFLoopCount: 0]] as CFDictionary)
        }
        let generator = AVAssetImageGenerator(asset: AVURLAsset(url: info.url))
        generator.appliesPreferredTrackTransform = true
        let edge = min(settings.maxEdge, max(info.width, info.height))
        generator.maximumSize = CGSize(width: edge, height: edge)
        generator.requestedTimeToleranceBefore = .zero
        generator.requestedTimeToleranceAfter = .zero
        var width = 0, height = 0
        var previous: CGImage?
        do {
            for index in 0..<count {
                try Task.checkCancellation()
                // Only ask for times that hold a picture (before the first or after the last frame there is none).
                let wanted = settings.start + Double(index) * settings.duration / Double(count)
                let last = info.videoEnd.isFinite ? info.videoEnd - 0.5 / Double(settings.fps) : wanted
                let time = min(max(wanted, info.videoStart), max(info.videoStart, last))
                let image: CGImage
                do {
                    image = try await generator.image(at: CMTime(seconds: time, preferredTimescale: 60000)).image
                } catch {
                    if error is CancellationError { throw error }
                    // One unreadable frame should not end the GIF: try the nearest frame, else repeat the previous one.
                    let loose = AVAssetImageGenerator(asset: generator.asset)
                    loose.appliesPreferredTrackTransform = true; loose.maximumSize = generator.maximumSize
                    loose.requestedTimeToleranceBefore = CMTime(seconds: 0.25, preferredTimescale: 600)
                    loose.requestedTimeToleranceAfter = CMTime(seconds: 0.25, preferredTimescale: 600)
                    var found = try? await loose.image(at: CMTime(seconds: time, preferredTimescale: 60000)).image
                    // Before the first picture there is nothing to repeat yet: look a little later for it.
                    var step = 0.05
                    while found == nil && previous == nil && step <= 1.0 {
                        found = try? await loose.image(at: CMTime(seconds: time + step, preferredTimescale: 60000)).image
                        step += 0.05
                    }
                    if let near = found { image = near }
                    else if let previous { image = previous }
                    else { throw error }
                }
                previous = image
                try Task.checkCancellation()
                width = image.width; height = image.height
                // Distribute centisecond rounding so 15/24 FPS clips keep their duration.
                let before = (Double(index) * settings.duration * 100 / Double(count)).rounded()
                let after = (Double(index + 1) * settings.duration * 100 / Double(count)).rounded()
                let delay = max(0.02, (after - before) / 100)
                autoreleasepool {
                    CGImageDestinationAddImage(destination, image, [
                        kCGImagePropertyGIFDictionary: [
                            kCGImagePropertyGIFDelayTime: delay,
                            kCGImagePropertyGIFUnclampedDelayTime: delay
                        ]
                    ] as CFDictionary)
                }
                await progress(Double(index + 1) / Double(count) * 0.95)
            }
            try Task.checkCancellation()
            guard CGImageDestinationFinalize(destination) else { throw failure("Could not finish writing the GIF.") }
            try Task.checkCancellation()
        } catch {
            generator.cancelAllCGImageGeneration()
            throw error
        }
        let bytes = try output.resourceValues(forKeys: [.fileSizeKey]).fileSize ?? 0
        guard bytes > 0 else { throw failure("The GIF was empty. Try a different clip.") }
        succeeded = true
        await progress(1)
        return GIFArtifact(url: output, bytes: bytes, width: width, height: height, frames: count, settings: settings)
    }
}
