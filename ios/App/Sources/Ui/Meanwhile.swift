// Someone changed what is being written: the difference from theirs to mine, and which stays
// (web/src/ui/Meanwhile.svelte).
import AnarchyShared
import SwiftUI

struct Meanwhile: View {
    @Environment(\.pages) var pages
    let note: String
    let label: String
    let theirs: String
    let mine: String
    let keep: () -> Void
    let take: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(note).letters().foregroundStyle(Tint.orangeInk)
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Tint.orange.opacity(0.14), in: RoundedRectangle(cornerRadius: 14))
            VStack(alignment: .leading, spacing: 0) {
                ForEach(Array(difference(theirs, mine).enumerated()), id: \.offset) { _, line in
                    Text(verbatim: sign(line.kind) + line.text)
                        .letters(Letters.s13, mono: true)
                        .padding(.horizontal, 12)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(ground(line.kind))
                }
            }
            .padding(.vertical, 8)
            .background(Tint.field, in: RoundedRectangle(cornerRadius: 16))
            .accessibilityElement(children: .contain)
            .accessibilityLabel(label)
            Flow {
                PillButton(text: pages.meanwhile_keepMine, fill: .strong, action: keep)
                PillButton(text: pages.meanwhile_takeTheirs, action: take)
            }
        }
    }

    private func sign(_ kind: DiffLine.Kind) -> String {
        switch kind {
        case .removed: "- "
        case .added: "+ "
        case .same: "  "
        }
    }

    private func ground(_ kind: DiffLine.Kind) -> Color {
        switch kind {
        case .removed: Tint.red.opacity(0.14)
        case .added: Tint.green.opacity(0.14)
        case .same: .clear
        }
    }
}
