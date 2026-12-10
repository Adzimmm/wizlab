import AppKit
import SwiftUI

@main struct WorkspaceTests {
    static func luminance(_ color: NSColor) -> Double {
        let rgb = color.usingColorSpace(.sRGB)!
        func linear(_ value: Double) -> Double { value <= 0.04045 ? value / 12.92 : pow((value + 0.055) / 1.055, 2.4) }
        return 0.2126 * linear(rgb.redComponent) + 0.7152 * linear(rgb.greenComponent) + 0.0722 * linear(rgb.blueComponent)
    }
    static func resolved(_ color: Color, dark: Bool) -> NSColor {
        var result = NSColor.black
        NSAppearance(named: dark ? .darkAqua : .aqua)!.performAsCurrentDrawingAppearance {
            result = NSColor(color).usingColorSpace(.sRGB)!
        }
        return result
    }
    @MainActor static func main() {
        for preset in StudioPalette.presets {
            let dark = resolved(StudioPalette.color(hex: preset.light, appearance: "Dark"), dark: true)
            let light = resolved(StudioPalette.color(hex: preset.light, appearance: "Light"), dark: false)
            let darkBackground = luminance(NSColor(white: 0.135, alpha: 1))
            let darkContrast = (luminance(dark) + 0.05) / (darkBackground + 0.05)
            let lightContrast = 1.05 / (luminance(light) + 0.05)
            precondition(darkContrast >= 4.5, "Dark accent contrast too low: \(preset.name)")
            precondition(lightContrast >= 4.5, "Light accent contrast too low: \(preset.name)")
            let system = StudioPalette.color(hex: preset.light, appearance: "System")
            precondition(abs(luminance(resolved(system, dark: true)) - luminance(dark)) < 0.001)
            precondition(abs(luminance(resolved(system, dark: false)) - luminance(light)) < 0.001)
            print("PASS \(preset.name): light \(String(format: "%.2f", lightContrast)):1; dark \(String(format: "%.2f", darkContrast)):1")
        }
        let state = UtilityState()
        for route in ["raw", "enhance", "gif", "image:Resize Images"] {
            state.selected = route; precondition(state.section == "image")
        }
        state.selected = "pdf:Merge PDF"; precondition(state.section == "pdf")
        state.selected = "compressor"; state.compressorCategory = "PDF"; precondition(state.section == "pdf")
        state.compressorCategory = "Image"; precondition(state.section == "image")
        state.selected = "history"; precondition(state.section == "history")
        precondition(ToolCatalog.image.contains { $0.id == "gif" && $0.title == "Video to GIF" })
        let mergeSession = state.pdfSession(.merge)
        mergeSession.format = "JPEG"
        precondition(state.pdfSession(.merge) === mergeSession, "PDF session lost on navigation")
        precondition(state.pdfSession(.merge).format == "JPEG", "PDF settings lost on navigation")
        precondition(state.pdfSession(.split) !== mergeSession, "PDF tools share wrong session")
        print("PASS category navigation and nested tool routing")
    }
}
