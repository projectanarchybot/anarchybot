// Lists on a phone (web/src/things/ListsPage.svelte and ListView.svelte): the person's own, the ready ones,
// the search of everything and what is in one of them.
import AnarchyShared
import SwiftUI

/// What the address of a ready list begins with, as on the web.
private let readyList = "@"
private let ownTones = ["violet", "blue", "pink", "green", "orange", "yellow"]
private let changesShown = 6

/// One line of the index: a list, how much of it waits and whether others are on it.
private struct ListEntry: Identifiable {
    let id: String
    let name: String
    let tone: String
    let icon: Art
    let count: Int
    let everybody: Bool
}

/// A name being given to something new, as a list or a folder, or to one there is.
struct NameSheet: View {
    @Environment(\.dismiss) var dismiss
    @Environment(\.pages) var pages
    let title: String
    @State var name = ""
    let done: (String) -> Void

    var body: some View {
        SheetBox(title: title) {
            PillField(hint: title, text: $name).accessibilityIdentifier("listName")
        } foot: {
            Submit(text: pages.things_keep) {
                let given = String(name.trimmingCharacters(in: .whitespaces).prefix(titleMost))
                dismiss()
                done(given)
            }
            .disabled(name.trimmingCharacters(in: .whitespaces).isEmpty)
        }
    }
}

struct ListsScreen: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let way: Way
    @State var searching = false
    @State var typed = ""
    @State var creating = false
    @State var noting = false

    private var text: String { typed.trimmingCharacters(in: .whitespaces) }

    var body: some View {
        let team = graph.team
        VStack(spacing: 0) {
            Header(title: words.apps["listas"] ?? "") {
                IconButton(art: Icons.search, label: pages.things_searchAll, size: 44) {
                    searching.toggle()
                    typed = ""
                }
                if !team.watches {
                    AddButton(label: pages.things_note) { noting = true }.accessibilityIdentifier("note")
                }
            }
            Listing(graph: graph, spacing: 4) {
                if searching {
                    PillField(hint: pages.things_searchAll, text: $typed, leading: Icons.search)
                }
                if searching && !text.isEmpty {
                    found
                } else {
                    index
                }
            }
        }
        .task(id: "\(team.workspace?.itemsRev ?? 0) \(text)") {
            let asked = text
            graph.tell {
                $0.read(Questions.lists)
                if !asked.isEmpty { $0.read(Questions.found(asked)) }
            }
        }
        .sheet(isPresented: $creating) {
            NameSheet(title: pages.things_createList) { create($0, everybody: false) }
        }
        .sheet(isPresented: $noting) { NoteSheet(graph: graph, way: way) }
    }

    private func create(_ name: String, everybody: Bool) {
        let command = Command.saveItem([
            "id": .text(newId()), "version": .number(0), "kind": "list", "title": .text(name), "list": .text(name),
            "everybody": .flag(everybody),
        ])
        graph.tell { $0.write(command) }
        way.go(.form("listas", name))
    }

    @ViewBuilder
    private var found: some View {
        let team = graph.team
        let things = team.things([Questions.found(text)])
        let reader = team.reader(words, pages)
        if things.isEmpty { Text(pages.things_nothingFound).letters().foregroundStyle(Tint.muted) }
        ForEach(things) { thing in
            ThingRow(view: thing.row(reader)) { open(thing) }
        }
    }

    /// A touch on something found goes where it is kept.
    private func open(_ thing: Item) {
        if thing.kind == "meal", let conversation = thing.conversationId {
            way.go(.chat(conversation, []))
        } else if thing.kind == "task" {
            way.show(.board)
        } else {
            way.go(.form("listas", thing.kind == "entry" ? thing.list : readyList + thing.kind))
        }
    }

    @ViewBuilder
    private var index: some View {
        let team = graph.team
        let counts = team.answer(Questions.lists)
        let own = ownLists(counts ?? []).enumerated().map { at, one in
            let shopping = pages.things_shopping.contains(one.list.lowercased())
            let icon = shopping ? Icons.shoppingBasket : at % ownTones.count == 1 ? Icons.luggage : Icons.gift
            return ListEntry(
                id: one.list, name: one.list, tone: ownTones[at % ownTones.count], icon: icon, count: one.open,
                everybody: one.everybody)
        }
        let ready = readyKinds.map { kind in
            let of = (counts ?? []).filter { $0.kind == kind }
            // What is kept to be had is counted whole; what waits, only what still does.
            let whole = kind == "contact" || kind == "habit"
            let count = of.reduce(0) { $0 + (whole ? $1.total : $1.open) }
            let look = lookOf(kind)
            return ListEntry(
                id: readyList + kind, name: pages.things_ready[kind] ?? kind, tone: look.tone, icon: look.art,
                count: count, everybody: of.contains { $0.everybody })
        }
        HStack {
            Heading(pages.things_yourLists).frame(maxWidth: .infinity, alignment: .leading)
            if !team.watches {
                IconButton(art: Icons.plus, label: pages.things_createList, size: 44) { creating = true }
                    .accessibilityIdentifier("createList")
            }
        }
        .frame(minHeight: 36)
        .padding(.leading, 10)
        if !own.isEmpty { group(own) }
        Heading(pages.things_readyLists).frame(minHeight: 36).padding(.leading, 10)
        group(ready)
        if counts != nil && own.isEmpty && ready.allSatisfy({ $0.count == 0 }) && !team.watches {
            let names = pages.things_listExamples_name
            Examples(
                examples: names.indices.map {
                    Example(
                        id: names[$0], name: names[$0], detail: pages.things_listExamples_detail[$0], color: "yellow")
                }
            ) { create($0, everybody: true) }
            .padding(.top, 12)
        }
    }

    /// The lists of one group, in one card, each the whole line a way into it.
    private func group(_ lines: [ListEntry]) -> some View {
        VStack(spacing: 2) {
            ForEach(lines) { line in
                Button {
                    way.go(.form("listas", line.id))
                } label: {
                    HStack(spacing: 12) {
                        Tile(art: line.icon, tone: line.tone)
                        Text(line.name)
                            .letters(Letters.s16, .medium)
                            .lineLimit(2)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        if line.everybody { Icon(art: Icons.users, ink: Tint.muted, size: 15) }
                        Note(String(line.count))
                    }
                    .padding(.horizontal, 10)
                    .frame(minHeight: 56)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
        }
        .padding(5)
        .boxed(radius: 22)
    }
}

/// One list, of the person or ready: what is in it, who else is on it and what changed.
struct ListScreen: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    @Environment(\.openURL) var openURL
    let graph: Graph
    let way: Way
    let address: String
    @State var typed = ""
    @State var writing: Writing?
    @State var naming = false
    @State var removing = false
    @State var clearing = false
    @State var showingChanges = false
    @State var listing = false
    @State var cleared: [String] = []

    private var ready: String? { address.hasPrefix(readyList) ? String(address.dropFirst()) : nil }
    private var name: String { ready == nil ? address : "" }
    private var kind: String { ready ?? "entry" }
    private var question: Question<[Item]> { Questions.things(kind, list: ready == nil ? name : nil) }

    private var everybody: Bool {
        ownLists(graph.team.answer(Questions.lists) ?? [])
            .first { $0.list.lowercased() == name.lowercased() }?.everybody ?? true
    }

    private var changes: [ListChange] { graph.team.answer(Questions.changes(kind, name)) ?? [] }

    private func mine(_ by: String) -> Bool { by == graph.team.me || by == graph.team.myName }

    /// When something happened, in a list of the latest.
    private func ago(_ at: Int64) -> String {
        now() - at < 60_000 ? pages.things_now : words.sentence(words.since(at))
    }

    var body: some View {
        let team = graph.team
        let inside = team.things([question]).filter {
            ready == nil ? $0.kind == "entry" && $0.list.lowercased() == name.lowercased() : $0.kind == kind
        }
        let open = inside.filter { $0.doneAt == nil }
        let done = inside.filter { $0.doneAt != nil }
        let marked = Dictionary(
            changes.filter { $0.what == "done" && $0.latest }.map { ($0.id, ($0.by, ago($0.at))) }
        ) { first, _ in first }
        let reader = team.reader(words, pages, marked: marked)
        let shopping = pages.things_shopping.contains(name.lowercased())
        let title = ready.map { pages.things_ready[$0] ?? $0 } ?? name
        VStack(spacing: 0) {
            Header(title: title, under: subtitle) {
                IconButton(art: Icons.ellipsis, label: pages.things_listMenu, size: 44) { listing = true }
                    .accessibilityIdentifier("listMenu")
            }
            Listing(graph: graph, spacing: ready == nil ? 4 : 10) {
                if !cleared.isEmpty {
                    HStack(spacing: 12) {
                        Text(pages.things_clearedCount(cleared.count))
                            .letters()
                            .frame(maxWidth: .infinity, alignment: .leading)
                        PillButton(text: pages.things_undo, fill: .quiet, height: 44) {
                            let undone = cleared.map { Command.undoItem($0) }
                            graph.tell { session in for command in undone { session.write(command) } }
                            cleared = []
                        }
                    }
                }
                if inside.isEmpty { Text(pages.things_emptyList).letters().foregroundStyle(Tint.muted) }
                if !open.isEmpty {
                    if ready == nil { Heading(pages.things_missing) }
                    ForEach(open) { row($0, reader) }
                }
                if !done.isEmpty {
                    HStack {
                        Heading(shopping && ready == nil ? pages.things_inCart : pages.things_doneTitle)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        if ready == nil && !team.watches {
                            PillButton(text: pages.things_clear, fill: .quiet, height: 44) { clearing = true }
                        }
                    }
                    ForEach(done) { row($0, reader) }
                }
            }
            if !team.watches { composer }
            Tabs(way: way, waiting: team.workspace?.requests.count ?? 0)
        }
        .task(id: "\(team.workspace?.itemsRev ?? 0) \(address)") {
            let (asked, of, list) = (question, kind, name)
            graph.tell {
                $0.read(Questions.lists)
                $0.read(asked)
                $0.read(Questions.changes(of, list))
            }
        }
        .sheet(item: $writing) { ThingForm(graph: graph, writing: $0) }
        .sheet(isPresented: $listing) { ChoiceSheet(title: pages.things_listMenu, choices: choices) }
        .sheet(isPresented: $naming) {
            NameSheet(title: pages.things_rename, name: name) { given in
                if given != name { change(to: given) }
            }
        }
        .sheet(isPresented: $removing) {
            Confirm(
                title: words.form_removeTitle(name), text: pages.things_removeListText,
                confirm: words.form_removeConfirm(name)
            ) { change(remove: true) }
        }
        .sheet(isPresented: $clearing) {
            Confirm(
                title: pages.things_clearTitle(done.count), text: pages.things_clearText, confirm: pages.things_clear
            ) {
                let ids = done.map(\.id)
                let removed = ids.map { Command.removeItem($0) }
                graph.tell { session in for command in removed { session.write(command) } }
                cleared = ids
            }
        }
        .sheet(isPresented: $showingChanges) { changed }
    }

    private var subtitle: String {
        if ready != nil { return "" }
        if !everybody { return pages.things_yours }
        let team = graph.team
        let others = (team.workspace?.people ?? []).filter { $0.id != team.me }.map(\.name)
        if others.isEmpty { return "" }
        var by = ""
        if let last = changes.first, !mine(last.by) {
            let did = changeSaid(last.what, "", last.title.lowercased()).trimmingCharacters(in: .whitespaces)
            by = pages.things_lastBy(did, ago(last.at).lowercased())
        }
        return pages.things_with(others) + by
    }

    private var choices: [Choice] {
        var found = [Choice(name: pages.things_changed) { showingChanges = true }]
        if !graph.team.watches && ready == nil {
            let shared = everybody
            found.append(Choice(name: pages.things_rename) { naming = true })
            found.append(
                Choice(name: shared ? pages.things_onlyMine : pages.things_share) { change(everybody: !shared) })
            found.append(Choice(name: pages.things_removeList, danger: true) { removing = true })
        }
        return found
    }

    private func change(to: String? = nil, everybody: Bool? = nil, remove: Bool = false) {
        let command = Command.changeList(name, to: to, everybody: everybody, remove: remove)
        graph.tell { $0.write(command) }
        if remove {
            dismiss()
        } else if let to {
            way.path[way.path.count - 1] = .form("listas", to)
        }
    }

    private func mark(_ item: Item, _ done: Bool) {
        let command = Command.finishItem(item.id, done: done)
        graph.tell { $0.write(command) }
    }

    private func row(_ item: Item, _ reader: RowReader) -> some View {
        let takesPart = !graph.team.watches
        let today = Days.text(Date())
        let touch: () -> Void = {
            if item.kind == "habit" {
                mark(item, !item.marks.contains(today))
            } else {
                writing = Writing(kinds: [item.kind], item: item)
            }
        }
        let open: (() -> Void)? = takesPart ? touch : nil
        let check: ((Bool) -> Void)? = takesPart ? { mark(item, $0) } : nil
        return ThingRow(view: item.row(reader), open: open, mark: check) { ending(item) }
    }

    /// What a row offers at its end, by its kind.
    @ViewBuilder
    private func ending(_ item: Item) -> some View {
        let link = item.field("address")
        if item.kind == "contact", let phone = item.data["phones"]?.items.first?.string,
            let url = URL(string: "tel:" + phone.filter { !$0.isWhitespace })
        {
            IconButton(art: Icons.phone, label: pages.things_call(item.title), size: 44) { openURL(url) }
        }
        // A link from outside is opened by the browser only.
        if item.kind == "bookmark" && link.hasPrefix("http"), let url = URL(string: link) {
            IconButton(art: Icons.arrowUpRight, label: pages.things_openNamed(item.title), size: 44) { openURL(url) }
        }
        if !graph.team.watches {
            if item.kind == "bookmark" && item.doneAt == nil {
                PillButton(text: pages.things_read, height: 44) { mark(item, true) }
            } else if item.kind == "upkeep" && item.doneAt == nil {
                PillButton(text: pages.things_doneButton, height: 44) { mark(item, true) }
            } else if item.kind == "habit" {
                IconButton(art: Icons.ellipsis, label: pages.things_changeNamed(item.title), size: 44) {
                    writing = Writing(kinds: [item.kind], item: item)
                }
            }
        }
    }

    @ViewBuilder
    private var composer: some View {
        HStack(spacing: 8) {
            if let ready {
                PillButton(text: pages.things_kinds_add[ready] ?? "", wide: true) {
                    writing = Writing(kinds: [ready])
                }
                .accessibilityIdentifier("addThing")
            } else {
                PillField(hint: pages.things_composerShort, text: $typed)
                    .submitLabel(.send)
                    .onSubmit(add)
                    .accessibilityIdentifier("listText")
                IconButton(
                    art: Icons.arrowUp, label: words.send, size: 48, fill: Tint.strong, ink: Tint.onStrong,
                    action: add
                )
                .accessibilityIdentifier("listAdd")
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 8)
    }

    private func add() {
        let written = splitMany(typed, language: words.language)
        if written.isEmpty { return }
        typed = ""
        let shared = everybody
        let commands = written.map { one in
            let (title, quantity) = quantityOf(one)
            var thing: [String: Value] = [
                "id": .text(newId()), "version": .number(0), "kind": "entry", "title": .text(title),
                "list": .text(name), "everybody": .flag(shared),
            ]
            if let quantity { thing["data"] = .object(["quantity": .text(quantity)]) }
            return Command.saveItem(thing)
        }
        graph.tell { session in for command in commands { session.write(command) } }
    }

    private func changeSaid(_ what: String, _ who: String, _ title: String) -> String {
        switch what {
        case "added": pages.things_changes_added(who, title)
        case "done": pages.things_changes_done(who, title)
        case "undone": pages.things_changes_undone(who, title)
        case "removed": pages.things_changes_removed(who, title)
        default: pages.things_changes_changed(who, title)
        }
    }

    /// What was done to a list and by whom, the latest first, with the way back.
    private var changed: some View {
        SheetBox(title: pages.things_changed) {
            if changes.isEmpty { Note(pages.things_nothingChanged) }
            ForEach(Array(changes.prefix(changesShown).enumerated()), id: \.offset) { _, change in
                let who = mine(change.by) ? pages.things_you : change.by
                HStack(spacing: 8) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(changeSaid(change.what, who, change.title.lowercased())).letters(Letters.s15, .medium)
                        Note(ago(change.at))
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    if change.latest && !graph.team.watches {
                        PillButton(text: pages.things_undo, fill: .quiet, height: 44) {
                            let command = Command.undoItem(change.id)
                            graph.tell { $0.write(command) }
                        }
                    }
                }
            }
        }
    }
}
