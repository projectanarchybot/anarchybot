// What the pages opened from the apps share: the head with what adds to them, and under it the line of no
// network, what was not taken and one list that scrolls.
import AnarchyShared
import SwiftUI

/// The round button that adds to a page.
struct AddButton: View {
    let label: String
    let action: () -> Void

    var body: some View {
        IconButton(art: Icons.plus, label: label, size: 44, fill: Tint.strong, ink: Tint.onStrong, action: action)
    }
}

/// What scrolls under the head of a page, with what has to be said before it.
struct Listing<Content: View>: View {
    @Environment(\.words) var words
    let graph: Graph
    var spacing = 14.0
    /// What the page itself has to say failed.
    var failed = ""
    @ViewBuilder let content: Content

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: spacing) {
                Offline(graph: graph)
                Failure(text: failed.isEmpty ? graph.team.denied.map { words.refusal[$0] ?? $0 } ?? "" : failed)
                content
            }
            .padding(.horizontal, 16)
            .padding(.bottom, 8)
        }
        .scrollDismissesKeyboard(.interactively)
    }
}

/// The small word over a part of a page.
struct Heading: View {
    let text: String

    init(_ text: String) {
        self.text = text
    }

    var body: some View {
        Text(text).letters(Letters.s13, .medium).foregroundStyle(Tint.muted).accessibilityAddTraits(.isHeader)
    }
}

/// Bars side by side, as web/src/ui/Segments.svelte. It says nothing: what it shows is written beside it.
struct Segments: View {
    let done: Int
    let total: Int
    let tone: Color

    var body: some View {
        HStack(spacing: 3) {
            ForEach(0..<total, id: \.self) { at in
                Capsule().fill(at < done ? tone : Tint.line).frame(height: 6)
            }
        }
        .accessibilityHidden(true)
    }
}
