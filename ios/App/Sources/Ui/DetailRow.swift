// A name with what stands under it, and the button that solves it at the end, as `Entry` of the Android app.
import AnarchyShared
import SwiftUI

struct DetailRow<Lead: View, End: View>: View {
    @Environment(\.dynamicTypeSize) private var letters
    private let title: String
    private let detail: String
    private let wrong: Bool
    private var open: (() -> Void)?
    private let lead: Lead
    private let end: End

    /// `wrong`: what is under the name went wrong.
    init(
        title: String, detail: String, wrong: Bool = false, @ViewBuilder lead: () -> Lead,
        @ViewBuilder end: () -> End
    ) {
        self.title = title
        self.detail = detail
        self.wrong = wrong
        self.lead = lead()
        self.end = end()
    }

    /// The same, where touching the name opens something.
    func opening(_ action: (() -> Void)?) -> Self {
        var row = self
        row.open = action
        return row
    }

    var body: some View {
        // With the largest letters the button goes under the words, which would have no width left.
        let layout =
            letters.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 8)) : AnyLayout(HStackLayout(spacing: 12))
        layout {
            if let open {
                Button(action: open) { named.contentShape(Rectangle()) }
                    .buttonStyle(.plain)
            } else {
                named
            }
            end
        }
        .frame(minHeight: 48)
    }

    private var named: some View {
        HStack(spacing: 12) {
            lead.accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(title).letters(Letters.s15, .semibold)
                if !detail.isEmpty {
                    Text(detail).letters(Letters.s13).foregroundStyle(wrong ? Tint.redInk : Tint.muted)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .multilineTextAlignment(.leading)
        .accessibilityElement(children: .combine)
    }
}

extension DetailRow where Lead == EmptyView {
    init(title: String, detail: String, wrong: Bool = false, @ViewBuilder end: () -> End) {
        self.init(title: title, detail: detail, wrong: wrong, lead: { EmptyView() }, end: end)
    }
}
