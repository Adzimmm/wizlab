import SwiftUI
import AppKit
import AVFoundation

// Video to GIF with a real video: the screen with the video player must appear (it crashed on macOS 27).
@main struct VideoPreviewReview {
 @MainActor static func main() async throws {
  _ = NSApplication.shared
  let video = URL(fileURLWithPath: CommandLine.arguments[1]), shot = URL(fileURLWithPath: CommandLine.arguments[2])
  let prefs = AppPreferences(), history = HistoryStore(fileURL: FileManager.default.temporaryDirectory.appendingPathComponent("vp-history-\(UUID().uuidString).json"))
  let gif = VideoGIFModel()
  gif.load(video)
  for _ in 0..<1800 where gif.info == nil && gif.error == nil { try await Task.sleep(for: .milliseconds(100)) }
  precondition(gif.info != nil, "video not read: \(gif.error ?? "")")
  let view = VideoGIFView().environmentObject(gif).environmentObject(prefs).environmentObject(history).frame(width: 1100, height: 800)
  let hosting = NSHostingView(rootView: view)
  let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1100, height: 800), styleMask: .borderless, backing: .buffered, defer: false)
  window.isReleasedWhenClosed = false; window.contentView = hosting
  hosting.layoutSubtreeIfNeeded(); try await Task.sleep(for: .milliseconds(1500)); hosting.layoutSubtreeIfNeeded()
  let rep = hosting.bitmapImageRepForCachingDisplay(in: hosting.bounds)!; hosting.cacheDisplay(in: hosting.bounds, to: rep)
  try rep.representation(using: .png, properties: [:])!.write(to: shot)
  gif.playClip(); try await Task.sleep(for: .milliseconds(800)); hosting.layoutSubtreeIfNeeded()
  window.contentView = nil
  print("PASS Video to GIF opens a video and shows the player")
  // Make the GIF and save it, as the buttons do.
  gif.generate()
  for _ in 0..<600 where gif.busy || (gif.artifact == nil && gif.error == nil) { try await Task.sleep(for: .milliseconds(100)) }
  precondition(gif.artifact != nil, "GIF not made: \(gif.error ?? "no error") · \(gif.status)")
  let out = FileManager.default.temporaryDirectory.appendingPathComponent("vp-out-\(UUID().uuidString)")
  gif.save(policy: OutputPolicy(folder: out, suffix: "_WiseLab", replace: false), history: history)
  for _ in 0..<300 where gif.busy || (gif.savedURL == nil && gif.error == nil) { try await Task.sleep(for: .milliseconds(100)) }
  precondition(gif.savedURL != nil, "GIF not saved: \(gif.error ?? "")")
  print("PASS GIF made and saved: \(gif.savedURL!.lastPathComponent) \(gif.artifact!.width)x\(gif.artifact!.height) \(gif.artifact!.frames) frames")
 }
}
