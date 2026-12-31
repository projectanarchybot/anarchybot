// The colours, letters and words the screens read, all of them from the web.
import AnarchyShared
import CoreText
import SwiftUI
import UIKit

extension EnvironmentValues {
    @Entry var words: any Words = PtWords()
    @Entry var pages: any PageWords = PtPageWords()
}

/// The colour a bot or an app goes by.
func tone(_ name: String) -> Color {
    switch name {
    case "orange": Tint.orange
    case "blue": Tint.blue
    case "green": Tint.green
    case "violet": Tint.violet
    case "pink": Tint.pink
    case "yellow": Tint.yellow
    case "red": Tint.red
    default: Tint.ink
    }
}

/// The colour of the words about what a bot is doing (web/src/lib/state.ts).
func stateInk(_ state: BotState) -> Color {
    switch state {
    case .waiting: Tint.orangeInk
    case .working: Tint.greenInk
    case .thinking: Tint.violetInk
    case .done: Tint.blueInk
    case .listening, .resting: Tint.muted
    }
}

extension Color {
    /// As the drawings write it: `0xRRGGBB`.
    init(hex: UInt32) {
        self.init(
            red: Double((hex >> 16) & 0xFF) / 255, green: Double((hex >> 8) & 0xFF) / 255,
            blue: Double(hex & 0xFF) / 255
        )
    }
}

/// What the drawings put dark in both themes: the visor of a face and the piece of a lit icon.
let darkPiece = Color(hex: 0x0B0C0E)

enum Weight: Int {
    case regular = 400
    case medium = 500
    case semibold = 600
}

private let weightAxis = 2_003_265_652
/// Titles sit closer, as on the web.
private let titleFrom = 20.0

private struct Lettered: ViewModifier {
    @Environment(\.dynamicTypeSize) private var chosen
    let size: LetterSize
    let weight: Weight
    let mono: Bool

    func body(content: Content) -> some View {
        let traits = UITraitCollection { $0.preferredContentSizeCategory = UIContentSizeCategory(chosen) }
        let metrics = UIFontMetrics(forTextStyle: .body)
        let variation = UIFontDescriptor.AttributeName(rawValue: kCTFontVariationAttribute as String)
        let descriptor = UIFontDescriptor(fontAttributes: [
            .family: mono ? "Geist Mono" : "Geist", variation: [weightAxis: weight.rawValue],
        ])
        let font = metrics.scaledFont(for: UIFont(descriptor: descriptor, size: size.font), compatibleWith: traits)
        // The web says the height of the line; the system takes the room between two.
        let extra = max(0, metrics.scaledValue(for: size.line, compatibleWith: traits) - font.lineHeight)
        content
            .font(Font(font))
            .tracking(size.font >= titleFrom ? -0.02 * font.pointSize : 0)
            .lineSpacing(extra)
            .padding(.vertical, extra / 2)
    }
}

extension View {
    func letters(_ size: LetterSize = Letters.s15, _ weight: Weight = .regular, mono: Bool = false) -> some View {
        modifier(Lettered(size: size, weight: weight, mono: mono))
    }
}
