// "Anotar": one field for everything, read by rules before it is kept (web/src/things/QuickNote.svelte).
import AnarchyShared
import SwiftUI

struct NoteSheet: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let way: Way
    @State private var typed = ""
    @State private var changing: Writing?

    private var lists: [KindCount] {
        (graph.team.answer(Questions.lists) ?? []).filter { $0.kind == "entry" || $0.kind == "list" }
    }

    private var read: Understood? {
        let text = typed.trimmingCharacters(in: .whitespaces)
        guard !text.isEmpty else { return nil }
        return understand(text, language: words.language, today: Days.text(Date()), lists: lists.map(\.list))
    }

    var body: some View {
        let read = read
        SheetBox(title: pages.things_note) {
            PillField(hint: pages.things_note, text: $typed)
                .onSubmit(save)
                .accessibilityIdentifier("noteText")
            if let read { preview(read) }
            PillButton(text: pages.things_usePhoto, height: 44, wide: true) {
                dismiss()
                if let helper = graph.team.bots.first {
                    way.go(.receipt(helper.id))
                } else {
                    way.go(.newBot)
                }
            }
        } foot: {
            Submit(text: pages.things_keep, action: save)
                .disabled(read == nil)
                .accessibilityIdentifier("saveNote")
        }
        // Changing what was read goes on in the form, and the note closes with it.
        .sheet(item: $changing) {
            dismiss()
        } content: {
            ThingForm(graph: graph, writing: $0)
        }
    }

    /// What was understood, which a touch opens to be changed.
    private func preview(_ read: Understood) -> some View {
        let (title, under) = line(read)
        let look = lookOf(kind(of: read))
        return Button {
            changing = Writing(kinds: [kind(of: read)], start: things(read)[0])
        } label: {
            HStack(spacing: 12) {
                Tile(art: look.art, tone: look.tone)
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).letters(Letters.s15, .semibold).lineLimit(2)
                    Note(under).lineLimit(2)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .fieldRow()
        }
        .buttonStyle(.plain)
        .accessibilityLabel(pages.things_changeNamed("\(title), \(under)"))
    }

    private func line(_ read: Understood) -> (String, String) {
        let name = pages.things_kinds_name[kind(of: read)] ?? ""
        let today = Days.text(Date())
        let said = { (day: String?) in
            day.map { dayLabel(words, pages, $0, today: today).lowercased() } ?? pages.things_noDate
        }
        switch read {
        case .entries(let titles, let list): return (titles.joined(separator: ", "), "\(name), \(listFor(list))")
        case .reminder(let title, let day): return (title, "\(name), \(said(day))")
        case .paid(let paid):
            let category = paid.category.flatMap { pages.things_categories[$0] }
            let parts = [name, said(paid.day), category].compactMap(\.self)
            return ("\(paid.title), \(paid.amountSaid(words))", parts.joined(separator: ", "))
        }
    }

    /// The list the entries go to: the one named, or the one for shopping.
    private func listFor(_ named: String?) -> String {
        named ?? lists.first { pages.things_shopping.contains($0.list.lowercased()) }?.list
            ?? pages.things_shoppingList
    }

    private func kind(of read: Understood) -> String {
        switch read {
        case .entries: "entry"
        case .reminder: "reminder"
        case .paid(let paid): paid.kind
        }
    }

    private func things(_ read: Understood) -> [Begun] {
        switch read {
        case .entries(let titles, let named):
            let list = listFor(named)
            let everybody = lists.first { $0.list == list }?.everybody ?? true
            return titles.map { Begun(title: $0, list: list, everybody: everybody) }
        case .reminder(let title, let day):
            return [Begun(title: title, day: day ?? "")]
        case .paid(let paid):
            var data: [String: Value] = [
                "amount": .object(["cents": .number(paid.cents), "currency": .text(paid.currency)])
            ]
            if paid.kind == "expense" {
                data["from"] = "written"
                if let category = paid.category { data["category"] = .text(pages.things_categories[category] ?? "") }
            }
            return [Begun(title: paid.title, data: data, day: paid.day ?? "")]
        }
    }

    private func save() {
        guard let read else { return }
        let kind = kind(of: read)
        let commands = things(read).map { begun in
            var thing: [String: Value] = [
                "id": .text(newId()), "version": .number(0), "kind": .text(kind), "title": .text(begun.title),
            ]
            if !begun.list.isEmpty { thing["list"] = .text(begun.list) }
            if let everybody = begun.everybody { thing["everybody"] = .flag(everybody) }
            if !begun.data.isEmpty { thing["data"] = .object(begun.data) }
            if !begun.day.isEmpty { thing["date"] = .text(begun.day) }
            return Command.saveItem(thing)
        }
        graph.tell { session in for command in commands { session.write(command) } }
        dismiss()
    }
}
