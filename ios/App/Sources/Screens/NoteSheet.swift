// "Anotar": one field for everything, read by rules before it is kept, as the Note of Android and
// web/src/things/QuickNote.svelte.
import AnarchyShared
import SwiftUI

struct NoteSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    @State var typed = ""
    /// The first thing meant, once the person chose to change it before it is kept.
    @State var changing: Writing?

    var body: some View {
        if let changing {
            ThingForm(graph: graph, writing: changing)
        } else {
            note
        }
    }

    private var note: some View {
        let team = graph.team
        let named = (team.answer(Questions.lists) ?? []).filter { $0.kind == "entry" || $0.kind == "list" }
        let today = Days.text(Date())
        let said = typed.trimmingCharacters(in: .whitespacesAndNewlines)
        let read =
            said.isEmpty
            ? nil : understand(said, language: words.language, today: today, lists: named.map(\.list))
        // The list the entries go to: the one named, or the one for shopping.
        var list = ""
        if case .entries(_, let chosen) = read {
            list =
                chosen ?? named.first { pages.things_shopping.contains($0.list.lowercased()) }?.list
                ?? pages.things_shoppingList
        }
        let everybody = named.first { $0.list == list }?.everybody ?? true
        let things =
            read?.things(list: list, everybody: everybody) { pages.things_categories[$0] } ?? []
        return SheetBox(title: pages.things_note) {
            PillField(hint: pages.things_note, text: $typed)
                .onSubmit { save(things) }
                .accessibilityIdentifier("noteText")
            if let read { meant(read, list: list, today: today, first: things.first) }
        } foot: {
            Submit(text: pages.things_keep) { save(things) }
                .accessibilityIdentifier("saveNote")
                .disabled(things.isEmpty)
        }
        .task(id: team.workspace?.itemsRev) { graph.tell { $0.read(Questions.lists) } }
    }

    /// What was understood, which a touch opens to be changed.
    private func meant(_ read: Understood, list: String, today: String, first: [String: Value]?) -> some View {
        let name = pages.things_kinds_name[read.kind] ?? read.kind
        let day = { (day: String?) in
            day.map { dayLabel(words, pages, $0, today: today).lowercased(with: words.locale) }
                ?? pages.things_noDate
        }
        let line: (title: String, under: String) =
            switch read {
            case .entries(let titles, _):
                (titles.joined(separator: ", "), "\(name), \(list)")
            case .reminder(let title, let date):
                (title, "\(name), \(day(date))")
            case .paid(_, let title, let cents, let currency, let date, let category):
                (
                    "\(title), \(words.money(Amount(cents: cents, currency: currency)))",
                    [name, day(date), category.flatMap { pages.things_categories[$0] }]
                        .compactMap(\.self).joined(separator: ", ")
                )
            }
        let look = lookOf(read.kind)
        return Button {
            changing = first.map { begun(read.kind, $0) }
        } label: {
            HStack(spacing: 12) {
                Tile(art: look.art, tone: look.tone)
                VStack(alignment: .leading, spacing: 0) {
                    Text(line.title).letters(Letters.s15, .semibold).lineLimit(2)
                    Note(line.under).lineLimit(2)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .frame(minHeight: 60)
            .background(Tint.field, in: RoundedRectangle(cornerRadius: 18))
            .contentShape(RoundedRectangle(cornerRadius: 18))
        }
        .buttonStyle(.plain)
        .accessibilityLabel(pages.things_changeNamed("\(line.title), \(line.under)"))
    }

    private func begun(_ kind: String, _ thing: [String: Value]) -> Writing {
        var start = Begun()
        start.title = thing["title"]?.string ?? ""
        if case .object(let data)? = thing["data"] { start.data = data }
        start.day = thing["date"]?.string ?? ""
        start.list = thing["list"]?.string ?? ""
        if case .flag(let flag)? = thing["everybody"] { start.everybody = flag }
        return Writing(kinds: [kind], start: start)
    }

    private func save(_ things: [[String: Value]]) {
        guard !things.isEmpty else { return }
        graph.tell { session in for thing in things { session.write(.saveItem(thing)) } }
        dismiss()
    }
}
