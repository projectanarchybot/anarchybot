// The bar at the foot of the three screens one goes between.
import AnarchyShared
import SwiftUI

private let tabs: [(key: String, tab: Tab)] = [
    ("inicio", .home), ("conversas", .chats), ("quadro", .board), ("apps", .apps),
]

struct Tabs: View {
    @Environment(\.words) var words
    /// Over a background the bar is glass of the menu's colours.
    @Environment(\.tones) var tones
    let way: Way
    let waiting: Int

    var body: some View {
        HStack(spacing: 4) {
            ForEach(tabs, id: \.key) { key, tab in
                button(key, tab, count: tab == .home ? waiting : 0)
            }
        }
        // Four side by side have no room for larger letters: as the bar of the system, a long press shows them.
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
        .padding(7)
        .boxed(radius: 100, fill: tones.panel, edge: tones.line)
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
    }

    @ViewBuilder
    private func button(_ key: String, _ tab: Tab, count: Int) -> some View {
        let current = way.tab == tab
        let look = appLooks[key]
        Button {
            way.show(tab)
        } label: {
            VStack(spacing: 2) {
                if let look {
                    Icon(art: look.icon, ink: current ? tone(look.color) : tones.muted, size: 20, lit: current)
                }
                Text(words.apps[key] ?? "")
                    .letters(Letters.s12, current ? .semibold : .medium)
                    .foregroundStyle(current ? tones.ink : tones.muted)
                    .lineLimit(1)
                    // The chosen one is wider in bold: it gets smaller before it is cut.
                    .minimumScaleFactor(0.7)
            }
            .frame(maxWidth: .infinity, minHeight: 50)
            .background(current ? tones.field : tones.over ? .clear : tones.panel, in: Capsule())
            .contentShape(Capsule())
            .overlay(alignment: .top) {
                if count > 0 { Count(number: count).offset(x: 18, y: 2) }
            }
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(current ? .isSelected : [])
        .accessibilityShowsLargeContentViewer()
        // The number is said as the value, with what it counts.
        .accessibilityLabel(words.apps[key] ?? "")
        .accessibilityValue(count > 0 ? "\(count) \(words.waitingForYou)" : "")
    }
}
