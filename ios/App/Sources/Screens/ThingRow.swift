// One line of a thing, whatever its kind, as web/src/things/Row.svelte.
import AnarchyShared
import SwiftUI

/// The most bars a habit is drawn with.
private let mostBars = 14

private func colorNamed(_ name: String) -> Color { tone(name) }

/// The drawing of a kind, coloured by its tone, as web/src/ui/IconTile.svelte.
struct Tile: View {
    let art: Art
    let tone: String
    var size = 36.0

    /// The word `tone` is also the name of the function that gives the colour of one.
    private var ink: Color { tone == "field" ? Tint.muted : colorNamed(tone) }

    var body: some View {
        Icon(art: art, ink: ink, size: size, lit: true)
    }
}

/// A box to mark, round and green once marked.
struct CheckMark: View {
    let done: Bool
    let label: String
    var mark: ((Bool) -> Void)?

    var body: some View {
        Button {
            mark?(!done)
        } label: {
            ZStack {
                Circle().fill(done ? Tint.green : .clear)
                Circle().strokeBorder(done ? Tint.green : Tint.outline, lineWidth: 1.5)
                if done { Icon(art: Icons.check, ink: .white, size: 15) }
            }
            .frame(width: 28, height: 28)
            .frame(width: 48, height: 48)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(mark == nil)
        .accessibilityLabel(label)
        .accessibilityAddTraits(done ? .isSelected : [])
    }
}

/// `open` is a touch on the words; `end` comes after the word that ends the line.
struct ThingRow<End: View>: View {
    @Environment(\.pages) private var pages
    let view: RowView
    var open: (() -> Void)?
    var mark: ((Bool) -> Void)?
    @ViewBuilder var end: End

    private var checked: Bool? {
        if case .check(let done) = view.lead { done } else { nil }
    }

    var body: some View {
        HStack(spacing: 10) {
            lead
            Button {
                open?()
            } label: {
                words.frame(maxWidth: .infinity, minHeight: 48, alignment: .leading).contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(open == nil)
            if !view.end.isEmpty && checked == nil { Text(view.end).letters(Letters.s15, .medium).lineLimit(1) }
            if let tag = view.tag { Tag(tag, ink: inkOf(view.tagTone), fill: Tint.field) }
            end
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 6)
        .frame(minHeight: 64)
        .boxed(radius: checked == nil ? 22 : 16)
    }

    @ViewBuilder
    private var lead: some View {
        switch view.lead {
        case .check(let done): CheckMark(done: done, label: pages.things_mark(view.title), mark: mark)
        case .letter(let letter, let tone):
            Text(letter)
                .letters(Letters.s15, .semibold)
                .foregroundStyle(inkOf(tone))
                .frame(width: 36, height: 36)
                .background(Tint.field, in: Circle())
                .accessibilityHidden(true)
        case .drawn(let art, let tone): Tile(art: art, tone: tone)
        case nil: EmptyView()
        }
    }

    private var words: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(view.title)
                .letters(Letters.s16, checked == nil ? .semibold : .regular)
                .foregroundStyle(checked == true ? Tint.muted : Tint.ink)
                .lineLimit(2)
            let under = [checked == nil ? "" : view.end, view.sub].filter { !$0.isEmpty }
            if !under.isEmpty { Note(under.joined(separator: ", ")).lineLimit(2) }
            if let done = view.done {
                Note(pages.things_ofWeek(done, view.of))
                Segments(done: min(done, mostBars), total: min(view.of, mostBars), tone: Tint.green)
            }
        }
    }
}

extension ThingRow where End == EmptyView {
    init(view: RowView, open: (() -> Void)? = nil, mark: ((Bool) -> Void)? = nil) {
        self.init(view: view, open: open, mark: mark) { EmptyView() }
    }
}

extension TeamState {
    /// Who looks, to tell what is theirs from what others wrote.
    func reader(
        _ words: any Words, _ pages: any PageWords, marked: [String: (String, String)] = [:]
    ) -> RowReader {
        RowReader(words: words, pages: pages, today: Days.text(Date()), mine: [me, myName], marked: marked)
    }
}
