import SwiftUI
import AppKit

enum StudioPalette {
    static let presets: [(name: String, light: String, dark: String)] = [
        ("Ocean", "#0057B8", "#80BEFF"), ("Iris", "#6A00A8", "#D3A1FF"),
        ("Rose", "#B00020", "#FF93AA"), ("Mint", "#006B3C", "#6FE0B1"),
        ("Amber", "#9A4D00", "#FFC477"), ("Lagoon", "#007C91", "#6DDDEB")
    ]
    static func color(hex: String, appearance: String) -> Color {
        let pair = presets.first { $0.light == hex } ?? presets[0]
        let light = NSColor(Color(hex: pair.light)), dark = NSColor(Color(hex: pair.dark))
        return Color(nsColor: NSColor(name: nil) { resolved in
            let isDark = appearance == "Dark" || (appearance == "System" && resolved.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua)
            return isDark ? dark : light
        })
    }
}

struct StudioButtonStyle: ButtonStyle {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    func makeBody(configuration: Configuration) -> some View {
        StudioHoverSurface(pressed: configuration.isPressed, reduceMotion: reduceMotion) { configuration.label }
    }
}
private struct StudioHoverSurface<Content: View>: View {
    let pressed: Bool
    let reduceMotion: Bool
    @ViewBuilder let content: () -> Content
    @EnvironmentObject private var preferences: AppPreferences
    @Environment(\.isEnabled) private var enabled
    @State private var hovering = false
    var body: some View {
        content()
            .overlay(RoundedRectangle(cornerRadius: 16).strokeBorder(preferences.accent.opacity(hovering && enabled ? 0.5 : 0), lineWidth: 1))
            .brightness(hovering && enabled ? 0.025 : 0)
            .scaleEffect(reduceMotion || !enabled ? 1 : pressed ? 0.985 : 1)
            .offset(y: !reduceMotion && hovering && enabled && !pressed ? -2 : 0)
            .animation(reduceMotion ? nil : .easeOut(duration: 0.16), value: hovering)
            .animation(reduceMotion ? nil : .easeOut(duration: 0.12), value: pressed)
            .onHover { hovering = $0 }
    }
}

struct StudioCard: ViewModifier {
    @Environment(\.colorScheme) private var scheme
    func body(content: Content) -> some View {
        content.background(scheme == .dark ? Color(hex: "#202226") : .white, in: RoundedRectangle(cornerRadius: 16))
            .overlay(RoundedRectangle(cornerRadius: 16).strokeBorder(Color.primary.opacity(scheme == .dark ? 0.09 : 0.07)))
            .shadow(color: .black.opacity(scheme == .dark ? 0.08 : 0.025), radius: 12, y: 4)
    }
}

struct StudioBackground: View {
    @Environment(\.colorScheme) var scheme
    @EnvironmentObject var preferences: AppPreferences
    var body: some View {
        ZStack {
            scheme == .dark ? Color(hex: "#17191D") : Color(hex: "#F4F5F8")
            RadialGradient(colors: [preferences.accent.opacity(0.035), .clear], center: .topTrailing, startRadius: 0, endRadius: 650)
        }.ignoresSafeArea()
    }
}
struct StudioHeading: View {
    @EnvironmentObject var preferences: AppPreferences
    let title: String
    let subtitle: String
    let icon: String
    var body: some View {
        HStack(spacing: 16) {
            VStack(alignment: .leading, spacing: 8) {
                Text(title).font(.system(size: 30, weight: .bold)).tracking(-0.8)
                Text(subtitle).font(.system(size: 13)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
            Spacer(minLength: 0)
            ColorfulToolIcon(symbol: icon)
        }
    }
}
struct ColorfulToolIcon: View {
    let symbol: String
    private var colors: [Color] {
        let palettes: [[Color]] = [[Color(hex: "#FF835D"), Color(hex: "#D83051")], [Color(hex: "#45B8FF"), Color(hex: "#215ED7")], [Color(hex: "#BA7EFF"), Color(hex: "#7439D6")], [Color(hex: "#25CBB5"), Color(hex: "#007C78")], [Color(hex: "#FFBC58"), Color(hex: "#C65B06")]]
        if symbol == "film.stack" { return [Color(hex: "#EE76A5"), Color(hex: "#A23FD1")] }
        return palettes[symbol.utf8.reduce(0) { $0 + Int($1) } % palettes.count]
    }
    var body: some View {
        Image(systemName: symbol).font(.system(size: 23, weight: .medium)).symbolRenderingMode(.hierarchical)
            .foregroundStyle(.white).frame(width: 54, height: 54)
            .background(LinearGradient(colors: colors, startPoint: .topLeading, endPoint: .bottomTrailing), in: RoundedRectangle(cornerRadius: 15))
            .overlay(RoundedRectangle(cornerRadius: 15).strokeBorder(.white.opacity(0.35)))
            .shadow(color: colors.last!.opacity(0.16), radius: 6, y: 3)
    }
}

struct StudioPrimaryButton: ButtonStyle {
    @EnvironmentObject private var preferences: AppPreferences
    @Environment(\.colorScheme) private var scheme
    @Environment(\.isEnabled) private var enabled
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.font(.system(size: 13, weight: .semibold))
            .padding(.horizontal, 18).padding(.vertical, 12)
            .foregroundStyle(enabled ? (scheme == .dark ? Color(hex: "#10141B") : .white) : .secondary)
            .background(enabled ? preferences.accent : Color.primary.opacity(0.08), in: RoundedRectangle(cornerRadius: 10))
            .opacity(configuration.isPressed ? 0.82 : 1)
            .scaleEffect(configuration.isPressed && !reduceMotion ? 0.98 : 1)
            .animation(reduceMotion ? nil : .easeOut(duration: 0.15), value: configuration.isPressed)
    }
}

struct WorkflowSteps: View {
    let current: Int
    var labels = ["Add files", "Choose a tool", "Save your result"]
    @EnvironmentObject private var preferences: AppPreferences
    var body: some View {
        HStack(spacing: 14) {
            ForEach(Array(labels.enumerated()), id: \.offset) { index, label in
                if index > 0 { Rectangle().fill(Color.primary.opacity(0.12)).frame(maxWidth: 32).frame(height: 1).accessibilityHidden(true) }
                HStack(spacing: 8) {
                    ZStack {
                        Circle().fill(index <= current ? preferences.accent.opacity(0.14) : Color.primary.opacity(0.05))
                        if index < current { Image(systemName: "checkmark").font(.system(size: 10, weight: .bold)) }
                        else { Text("\(index + 1)").font(.system(size: 10, weight: .bold, design: .monospaced)) }
                    }.frame(width: 24, height: 24).foregroundStyle(index <= current ? preferences.accent : .secondary)
                    Text(label).font(.system(size: 11, weight: index == current ? .semibold : .regular))
                        .foregroundStyle(index == current ? .primary : .secondary)
                }.accessibilityElement(children: .combine)
            }
            Spacer(minLength: 0)
        }
    }
}

struct StudioDropArea: View {
    let title: String
    let detail: String
    let symbol: String
    var buttonTitle = "Choose files"
    let choose: () -> Void
    let add: ([URL]) -> Void
    @State private var targeted = false
    @EnvironmentObject private var preferences: AppPreferences
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    var body: some View {
        Button(action: choose) {
            HStack(spacing: 18) {
                Image(systemName: symbol).font(.system(size: 25, weight: .light)).foregroundStyle(preferences.accent)
                    .frame(width: 58, height: 58).background(preferences.accent.opacity(0.09), in: RoundedRectangle(cornerRadius: 14))
                VStack(alignment: .leading, spacing: 7) {
                    Text(targeted ? "Drop to add your files" : title).font(.system(size: 15, weight: .semibold)).foregroundStyle(.primary)
                    Text(detail).font(.system(size: 12)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                }
                Spacer(minLength: 8)
                Text(buttonTitle).font(.system(size: 12, weight: .semibold)).foregroundStyle(preferences.accent)
                    .padding(.horizontal, 16).padding(.vertical, 10)
                    .background(preferences.accent.opacity(0.10), in: RoundedRectangle(cornerRadius: 9))
            }.padding(22).frame(maxWidth: .infinity, minHeight: 112)
                .background(preferences.accent.opacity(targeted ? 0.10 : 0.025), in: RoundedRectangle(cornerRadius: 16))
                .overlay(RoundedRectangle(cornerRadius: 16).strokeBorder(preferences.accent.opacity(targeted ? 0.8 : 0.32), style: StrokeStyle(lineWidth: 1, dash: [5, 4])))
                .contentShape(RoundedRectangle(cornerRadius: 16))
        }.buttonStyle(.plain)
            .dropDestination(for: URL.self) { urls, _ in
                let local = urls.filter(\.isFileURL)
                guard !local.isEmpty else { return false }
                add(local); return true
            } isTargeted: { targeted = $0 }
            .animation(reduceMotion ? nil : .easeOut(duration: 0.18), value: targeted)
            .accessibilityLabel(buttonTitle + ". " + title + ". " + detail)
    }
}
extension View {
    func studioCard() -> some View {
        modifier(StudioCard())
    }
}


// Render hover hints in the workspace overlay so adjacent panels cannot clip them.
struct StudioTooltipAnchor {
    let bounds: Anchor<CGRect>
    let text: String
    let trailing: Bool
}
struct StudioTooltipKey: PreferenceKey {
    static var defaultValue: [StudioTooltipAnchor] { [] }
    static func reduce(value: inout [StudioTooltipAnchor], nextValue: () -> [StudioTooltipAnchor]) { value += nextValue() }
}
private struct StudioFastHelp: ViewModifier {
    let text: String
    let trailing: Bool
    @State private var hovering = false
    func body(content: Content) -> some View {
        content
            .onHover { hovering = $0 }
            .onDisappear { hovering = false }
            .accessibilityHint(text)
            .anchorPreference(key: StudioTooltipKey.self, value: .bounds) { anchor in
                hovering && !text.isEmpty ? [StudioTooltipAnchor(bounds: anchor, text: text, trailing: trailing)] : []
            }
    }
}
private struct StudioTooltipBubble: View {
    let text: String
    let bounds: CGRect
    let size: CGSize
    let trailing: Bool
    @State private var measured = CGSize(width: 180, height: 32)
    var body: some View {
        Text(text).font(.system(size: 12, weight: .medium))
            .foregroundStyle(Color(nsColor: .labelColor))
            .frame(width: min(260, max(24, ceil((text as NSString).size(withAttributes: [.font: NSFont.systemFont(ofSize: 12, weight: .medium)]).width))))
            .fixedSize(horizontal: false, vertical: true)
            .padding(.horizontal, 10).padding(.vertical, 7)
            .background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 7))
            .overlay(RoundedRectangle(cornerRadius: 7).stroke(Color.primary.opacity(0.15)))
            .shadow(color: .black.opacity(0.16), radius: 5, y: 2)
            .background(GeometryReader { g in Color.clear.onAppear { measured = g.size }.onChange(of: g.size) { _, value in measured = value } })
            .position(x: min(max(measured.width / 2 + 8, trailing ? bounds.maxX + 8 + measured.width / 2 : bounds.midX), max(measured.width / 2 + 8, size.width - measured.width / 2 - 8)),
                      y: min(max(measured.height / 2 + 8, trailing ? bounds.midY : (bounds.maxY + measured.height + 12 < size.height ? bounds.maxY + 8 + measured.height / 2 : bounds.minY - 8 - measured.height / 2)), max(measured.height / 2 + 8, size.height - measured.height / 2 - 8)))
            .allowsHitTesting(false).accessibilityHidden(true)
    }
}
extension View {
    func fastHelp(_ text: String, trailing: Bool = false) -> some View { modifier(StudioFastHelp(text: text, trailing: trailing)) }
    func fastTooltips() -> some View {
        overlayPreferenceValue(StudioTooltipKey.self) { values in
            GeometryReader { geometry in
                if let hint = values.last {
                    StudioTooltipBubble(text: hint.text, bounds: geometry[hint.bounds], size: geometry.size, trailing: hint.trailing)
                }
            }.allowsHitTesting(false)
        }
        // A popover owns its own overlay; do not leak its anchors to the parent window.
        .transformPreference(StudioTooltipKey.self) { $0 = [] }
    }
}
