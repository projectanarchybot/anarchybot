// The bar on top of the screens of the app, apart from the pieces it shares with the sheet of the system:
// what it opens is a screen, which that one has none of.
import AnarchyShared
import SwiftUI

/// The bar on top of a screen that was opened from another.
struct Header<Actions: View>: View {
    @Environment(\.words) var words
    @Environment(\.dismiss) var dismiss
    let title: String
    var under = ""
    /// Where going back means something other than leaving the screen.
    var back: (() -> Void)?
    /// What touching the title opens, where it names something with a page of its own.
    var opens: Screen?
    @ViewBuilder var actions: Actions

    var body: some View {
        HStack(spacing: 4) {
            IconButton(art: Icons.chevronLeft, label: words.back, size: 44, drawn: 22) {
                if let back { back() } else { dismiss() }
            }
            if let opens {
                NavigationLink(value: opens) { named }.buttonStyle(.plain).accessibilityIdentifier("headerOpens")
            } else {
                named
            }
            actions
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 6)
    }

    private var named: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(title).letters(Letters.s16, .semibold).lineLimit(2).accessibilityAddTraits(.isHeader)
            if !under.isEmpty { Text(under).letters(Letters.s13).foregroundStyle(Tint.muted).lineLimit(1) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(Rectangle())
    }
}

extension Header where Actions == EmptyView {
    init(title: String, back: (() -> Void)? = nil) {
        self.init(title: title, back: back) { EmptyView() }
    }
}
