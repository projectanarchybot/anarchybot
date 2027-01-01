// What the bots know of the person, on a phone (web/src/about): the sentences by subject, the documents and
// what was forgotten.
import AnarchyShared
import QuickLook
import SwiftUI

/// How long the way back from forgetting stays in sight.
private let undoStays = 8
/// How many of the latest days of the diary are shown, and how far back they are looked for.
private let diaryShown = 3
private let diaryDays = 30.0
/// How many characters all the pinned sentences may take together (`PIN_ROOM` of the web).
private let pinRoom = 600
private let sentenceMost = 2_000
private let pasteMost = 100_000
/// How many of those brought are shown before asking for the rest.
private let atFirst = 4
private let subjects = ["family", "way", "home", "work", "health", "money", "other"]

private func subjectSaid(_ pages: any PageWords, _ of: String) -> String {
    switch of {
    case "family": pages.about_subjects_family
    case "way": pages.about_subjects_way
    case "home": pages.about_subjects_home
    case "work": pages.about_subjects_work
    case "health": pages.about_subjects_health
    case "money": pages.about_subjects_money
    default: pages.about_subjects_other
    }
}

/// Where a sentence came from (web/src/about/origin.ts).
private func originSaid(
    _ origin: String, at: Int64, by agentId: String, _ words: any Words, _ pages: any PageWords, _ team: TeamState
) -> String {
    switch origin {
    case "told": pages.about_told(words.monthSaid(at))
    case "calendar": pages.about_fromCalendar
    case "correction": pages.about_fromCorrections
    case "document": pages.about_fromDocument
    case "imported": pages.about_imported
    default: pages.about_noticed(team.agent(agentId).name, "")
    }
}

struct AboutScreen: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    let graph: Graph
    let way: Way
    @State private var part = "known"
    @State private var searching = false
    @State private var typed = ""
    @State private var importing = false
    @State private var correcting: Fact?
    @State private var menu: Fact?
    @State private var gone: String?
    @State private var choosing = false
    @State private var sending = 0
    @State private var failure = ""
    @State private var shown: URL?
    @State private var revealed: [String: String] = [:]

    private var wanted: String { searching ? typed.trimmingCharacters(in: .whitespaces).lowercased() : "" }
    private var from: String { Days.text(Date(timeIntervalSinceNow: -diaryDays * 86_400)) }

    private func holds(_ said: String?...) -> Bool {
        wanted.isEmpty || said.contains { $0?.lowercased().contains(wanted) == true }
    }

    private func facts(_ archived: Bool) -> [Fact]? {
        graph.team.answer(Questions.facts(archived))?
            .after(graph.team.writes, archived: archived)
            .filter { holds($0.text, $0.former?.text, subjectSaid(pages, $0.subject ?? "other")) }
    }

    var body: some View {
        let team = graph.team
        let known = facts(false)
        let forgotten = facts(true)
        let documents = team.things([Questions.things("document")]).filter { $0.kind == "document" && holds($0.title) }
        VStack(spacing: 0) {
            Header(title: words.apps["sobre"] ?? "") {
                IconButton(art: Icons.search, label: pages.about_search, size: 44) {
                    searching.toggle()
                    typed = ""
                }
                .accessibilityIdentifier("searchAbout")
                if part == "documents" && !team.watches {
                    AddButton(label: pages.about_keepDocument) { choosing = true }
                        .accessibilityIdentifier("keepDocument")
                }
            }
            Listing(graph: graph, spacing: 10) {
                Segmented(
                    name: pages.about_parts,
                    options: [
                        ("known", pages.about_known), ("documents", pages.about_documents),
                        ("forgotten", pages.about_forgotten),
                    ],
                    chosen: part
                ) { part = $0 }
                if searching { PillField(hint: pages.about_searchFor, text: $typed, leading: Icons.search) }
                if let gone {
                    HStack(spacing: 12) {
                        Text(pages.about_forgot).letters().frame(maxWidth: .infinity, alignment: .leading)
                        PillButton(text: pages.things_undo, fill: .quiet, height: 44) {
                            send(.restoreFact(gone))
                            self.gone = nil
                        }
                    }
                }
                if part == "known" && wanted.isEmpty { questions }
                if !wanted.isEmpty && known?.isEmpty == true && forgotten?.isEmpty == true && documents.isEmpty {
                    Text(pages.about_nothingFound).letters().foregroundStyle(Tint.muted)
                }
                if let known, wanted.isEmpty ? part == "known" : !known.isEmpty { sentences(known) }
                if wanted.isEmpty ? part == "documents" : !documents.isEmpty { papers(documents) }
                if let forgotten, wanted.isEmpty ? part == "forgotten" : !forgotten.isEmpty { past(forgotten) }
                if part == "known" && wanted.isEmpty {
                    diary
                    if !team.watches {
                        PillButton(text: pages.about_bring, wide: true) { importing = true }
                            .accessibilityIdentifier("bring")
                    }
                }
            }
        }
        .task(id: team.workspace?.memoryRev) {
            graph.tell {
                $0.read(Questions.facts(false))
                $0.read(Questions.facts(true))
                $0.read(Questions.memory)
                $0.read(Questions.findings)
            }
        }
        .task(id: team.workspace?.itemsRev) {
            let diary = Questions.diary(from)
            graph.tell {
                $0.read(Questions.things("document"))
                $0.read(Questions.documentFiles)
                $0.read(diary)
            }
        }
        .task(id: gone) {
            guard gone != nil, (try? await Task.sleep(for: .seconds(undoStays))) != nil else { return }
            gone = nil
        }
        .fileImporter(isPresented: $choosing, allowedContentTypes: [.item], allowsMultipleSelection: true) { result in
            keep((try? result.get()) ?? [])
        }
        .quickLookPreview($shown)
        .sheet(item: $menu) { fact in ChoiceSheet(title: fact.text, choices: choices(fact)) }
        .sheet(item: $correcting) { fact in
            CorrectSheet(graph: graph, fact: fact, known: facts(false) ?? []) { forget(fact.id) }
        }
        .sheet(isPresented: $importing) { ImportSheet(graph: graph) }
        .privacySensitive()
    }

    private func send(_ command: Command) {
        graph.tell { $0.write(command) }
    }

    private func forget(_ id: String) {
        send(.removeMemoryNote(id))
        gone = id
    }

    private func choices(_ fact: Fact) -> [Choice] {
        var found: [Choice] = []
        if !fact.confirmed { found.append(Choice(name: pages.about_thatsIt) { send(.confirmFact(fact.id)) }) }
        found.append(Choice(name: pages.about_correct) { correcting = fact })
        found.append(
            Choice(name: fact.pinned ? pages.about_stopRemembering : pages.about_remember) {
                send(.pinFact(fact.id, !fact.pinned))
            })
        if let source = fact.conversation {
            found.append(Choice(name: pages.about_seeConversation) { way.go(.chat(source.id, [])) })
        }
        found.append(Choice(name: pages.about_forget, danger: true) { forget(fact.id) })
        return found
    }

    /// What waits for an answer: what a bot would keep, and what repeats or clashes.
    @ViewBuilder
    private var questions: some View {
        let team = graph.team
        let proposals = (team.answer(Questions.memory)?.proposals ?? [])
            .answered(team.writes)
            .filter { $0.origin != "imported" }
        ForEach(proposals) { asked($0) }
        ForEach((team.answer(Questions.findings)?.list ?? []).decided(team.writes)) { asked($0) }
    }

    private func asked(_ proposal: Proposal) -> some View {
        Card(edge: Tint.orange) {
            Faced(bot: graph.team.agent(proposal.agentId), size: 44) {
                Text(proposal.title ?? pages.about_mayRemember).letters(Letters.s16, .semibold)
                Text(proposal.text).letters()
            }
            if !graph.team.watches {
                HStack(spacing: 8) {
                    PillButton(text: pages.about_no, wide: true) { send(.answerProposal(proposal.id, keep: false)) }
                    PillButton(text: pages.about_yes, fill: .strong, wide: true) {
                        send(.answerProposal(proposal.id, keep: true, everyone: true))
                    }
                }
            }
        }
    }

    private func asked(_ finding: Finding) -> some View {
        let clash = finding.kind == "clash"
        // Both are sentences kept, so that one of them may be chosen or the two become one.
        let kept = finding.one.noteId != nil && finding.other.noteId != nil
        let decide = { (verdict: String) in send(.answerFinding(finding.id, verdict)) }
        return Card {
            Text(clash ? pages.about_which : pages.about_joinThese).letters(Letters.s16, .semibold)
            ForEach([(finding.one, "one"), (finding.other, "other")], id: \.1) { side, verdict in
                Button {
                    decide(verdict)
                } label: {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(side.text).letters(Letters.s15, .semibold)
                        if let from = cameFrom(side) { Note(from) }
                    }
                    .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .disabled(!clash || !kept || graph.team.watches)
            }
            if !graph.team.watches {
                if clash {
                    PillButton(text: pages.about_both, fill: .quiet, height: 44) { decide("neither") }
                } else {
                    HStack(spacing: 8) {
                        PillButton(text: pages.about_leave, wide: true) { decide("neither") }
                        if kept { PillButton(text: pages.about_join, fill: .strong, wide: true) { decide("join") } }
                    }
                }
            }
        }
    }

    private func cameFrom(_ side: Side) -> String? {
        guard side.noteId != nil else { return pages.about_rules(graph.team.agent(side.agentId).name) }
        guard let origin = side.origin, let at = side.at else { return nil }
        return originSaid(origin, at: at, by: side.agentId, words, pages, graph.team)
    }

    @ViewBuilder
    private func sentences(_ facts: [Fact]) -> some View {
        if !wanted.isEmpty { Heading(pages.about_known) }
        if facts.isEmpty && wanted.isEmpty {
            Text(pages.about_nothingKnown).letters().foregroundStyle(Tint.muted)
        }
        ForEach(subjects, id: \.self) { subject in
            let of = facts.filter { ($0.subject ?? "other") == subject }
            if !of.isEmpty {
                VStack(alignment: .leading, spacing: 8) {
                    Heading(subjectSaid(pages, subject))
                    Card { ForEach(of) { sentence($0) } }
                }
            }
        }
    }

    private func sentence(_ fact: Fact) -> some View {
        HStack(spacing: 4) {
            VStack(alignment: .leading, spacing: 2) {
                Text(fact.text).letters(Letters.s16)
                Note(cameFrom(fact))
                if !fact.confirmed { Tag(pages.about_supposed, ink: inkOf("yellow")) }
            }
            .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
            if fact.pinned {
                IconButton(art: Icons.pin, label: pages.about_pinned(fact.text), size: 44) {
                    send(.pinFact(fact.id, false))
                }
            }
            IconButton(art: Icons.ellipsis, label: pages.about_more(fact.text), size: 44) { menu = fact }
        }
    }

    /// Where it came from, or what it was before it was corrected.
    private func cameFrom(_ fact: Fact) -> String {
        if let former = fact.former { return pages.about_wasUntil(former.text, words.monthSaid(former.until)) }
        return originSaid(fact.origin ?? "told", at: fact.at, by: fact.agentId, words, pages, graph.team)
    }

    @ViewBuilder
    private func papers(_ documents: [Item]) -> some View {
        let files = Dictionary(
            (graph.team.answer(Questions.documentFiles) ?? []).map { ($0.itemId, $0) }
        ) { first, _ in first }
        if !wanted.isEmpty { Heading(pages.about_documents) }
        if sending > 0 { Note(pages.about_keeping) }
        Failure(text: failure)
        if documents.isEmpty { Text(pages.about_noDocuments).letters().foregroundStyle(Tint.muted) }
        ForEach(documents) { paper($0, files[$0.id]) }
    }

    private func paper(_ item: Item, _ file: KeptFile?) -> some View {
        let ends = item.numberEnds
        let expires = item.field("expires")
        let number = revealed[item.id]
        var said: [String] = []
        if let number {
            said.append(pages.about_numberIs(number))
        } else if let ends {
            said.append(pages.about_numberEnds(ends))
        }
        if let date = Days.date(expires) {
            let day = words.dayOfMonthSaid(date)
            said.append(expires < Days.text(Date()) ? pages.about_expired(day) : pages.about_expires(day))
        } else if let file, ends == nil {
            said.append("\(kindSaid(file)), \(words.fileSize(file.bytes))")
        }
        let art = ends != nil ? Icons.contact : expires.isEmpty ? Icons.fileText : Icons.calendarClock
        return Card {
            HStack(spacing: 12) {
                Icon(art: art, ink: Tint.muted, size: 24)
                Button {
                    if let file { open(item.id, file.name) }
                } label: {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(item.title).letters(Letters.s15, .semibold).lineLimit(2)
                        if !said.isEmpty { Note(said.joined(separator: ". ")) }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .disabled(file == nil)
                if ends != nil {
                    IconButton(art: Icons.eye, label: pages.about_showNumber(item.title), size: 44) { reveal(item.id) }
                }
            }
        }
    }

    private func kindSaid(_ file: KeptFile) -> String {
        if file.extension == "pdf" { return "PDF" }
        if file.kind == "image" { return pages.about_image }
        return file.kind == "text" ? pages.about_textFile : pages.about_file
    }

    private func reveal(_ id: String) {
        if revealed.removeValue(forKey: id) != nil { return }
        guard let session = graph.session else { return }
        Task {
            if let number = await session.reveal(id, "number") { revealed[id] = number }
        }
    }

    /// Brings the document and shows it. Only the last one stays on the phone.
    private func open(_ id: String, _ name: String) {
        guard let session = graph.session else { return }
        let folder = URL.temporaryDirectory.appending(path: "opened", directoryHint: .isDirectory)
        let file = folder.appending(path: URL(filePath: name).lastPathComponent)
        Task {
            try? FileManager.default.removeItem(at: folder)
            try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            if await session.download("/documents/\(id)", into: file) {
                shown = file
            } else {
                failure = words.pill_offline
            }
        }
    }

    private func keep(_ urls: [URL]) {
        guard let session = graph.session else { return }
        failure = ""
        for url in urls {
            let opened = url.startAccessingSecurityScopedResource()
            let copy = try? Attached(copying: url)
            if opened { url.stopAccessingSecurityScopedResource() }
            guard let copy else { continue }
            sending += 1
            Task {
                let status = await session.keepDocument(copy.name, file: copy.file)
                sending -= 1
                try? FileManager.default.removeItem(at: copy.file)
                // 201 is kept, 200 was kept already.
                if status != 201 && status != 200 {
                    failure = status.map { words.refusal[String($0)] ?? String($0) } ?? words.pill_offline
                }
            }
        }
    }

    @ViewBuilder
    private func past(_ forgotten: [Fact]) -> some View {
        if wanted.isEmpty {
            Note(pages.about_forgottenNote)
            if forgotten.isEmpty { Text(pages.about_nothingForgotten).letters().foregroundStyle(Tint.muted) }
        } else {
            Heading(pages.about_forgotten)
        }
        ForEach(forgotten) { fact in
            Card {
                Text(fact.text).letters(Letters.s15, .semibold)
                Note(pages.about_unusedSince(words.monthSaid(fact.usedAt)))
                PillButton(text: pages.about_bringBack, height: 44) { send(.restoreFact(fact.id)) }
                    .accessibilityLabel("\(pages.about_bringBack): \(fact.text)")
            }
        }
    }

    @ViewBuilder
    private var diary: some View {
        let days = graph.team.things([Questions.diary(from)])
            .filter { $0.kind == "diary" }
            .sorted { ($0.day ?? "") > ($1.day ?? "") }
            .prefix(diaryShown)
        if !days.isEmpty {
            Card {
                Text(pages.about_diary).letters(Letters.s16, .semibold)
                ForEach(Array(days)) { one in
                    VStack(alignment: .leading, spacing: 2) {
                        Text(one.title).letters().lineLimit(3)
                        if let day = one.day { Note(dayLabel(words, pages, day, today: Days.text(Date()))) }
                    }
                    .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                }
            }
        }
    }
}

private struct CorrectSheet: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let fact: Fact
    let known: [Fact]
    let forget: () -> Void
    @State private var text: String
    @State private var subject: String
    @State private var pinned: Bool

    init(graph: Graph, fact: Fact, known: [Fact], forget: @escaping () -> Void) {
        self.graph = graph
        self.fact = fact
        self.known = known
        self.forget = forget
        _text = State(initialValue: fact.text)
        _subject = State(initialValue: fact.subject ?? "other")
        _pinned = State(initialValue: fact.pinned)
    }

    private var written: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    private var room: Int {
        let taken = known.filter { $0.pinned && $0.id != fact.id }.reduce(0) { $0 + $1.text.count }
        return max(pinRoom - taken - (pinned ? written.count : 0), 0)
    }

    var body: some View {
        SheetBox(title: pages.about_correct) {
            FieldLabel(pages.about_sentence)
            PillField(hint: pages.about_sentence, text: $text, lines: 3)
                .accessibilityIdentifier("factText")
            FieldLabel(pages.about_subject)
            ForEach(subjects, id: \.self) { one in
                OptionRow(text: subjectSaid(pages, one), on: one == subject) { subject = one }
            }
            SwitchLine(label: pages.about_remember, on: $pinned)
            Note(pages.about_room(String(room)))
            if let former = fact.former {
                Text(pages.about_was(former.text)).letters(Letters.s15, .semibold)
                Note(pages.about_between(words.monthSaid(former.since), words.monthSaid(former.until)))
            }
            Submit(text: words.form_save, action: save)
                .disabled(written.isEmpty)
                .accessibilityIdentifier("saveFact")
            PillButton(text: pages.about_forget, fill: .quiet, wide: true) {
                forget()
                dismiss()
            }
        }
    }

    private func save() {
        let sentence = String(written.prefix(sentenceMost))
        var commands: [Command] = []
        // What is let go first makes room, and what is kept is measured as corrected.
        if !pinned && fact.pinned { commands.append(.pinFact(fact.id, false)) }
        if sentence != fact.text || subject != fact.subject ?? "other" {
            commands.append(.correctFact(fact.id, text: sentence, subject: subject))
        }
        if pinned && !fact.pinned { commands.append(.pinFact(fact.id, true)) }
        let said = commands
        graph.tell { session in said.forEach { session.write($0) } }
        dismiss()
    }
}

/// Brings what another assistant knew of the person: pasted, read by a bot and kept only after a yes.
private struct ImportSheet: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    @State private var pasted = ""
    @State private var reading = false
    @State private var nothing = false
    @State private var failure = ""
    @State private var all = false
    @State private var left: Set<String> = []
    @State private var answered = false

    /// What was read and waits for a yes, whether now or before the page was left.
    private var waiting: [Proposal] {
        (graph.team.answer(Questions.memory)?.proposals ?? [])
            .answered(graph.team.writes)
            .filter { $0.origin == "imported" }
    }

    var body: some View {
        let waiting = waiting
        SheetBox(title: waiting.isEmpty ? pages.about_bring : pages.about_whatCame) {
            if waiting.isEmpty {
                FieldLabel(pages.about_paste)
                PillField(hint: pages.about_paste, text: $pasted, lines: 6)
                    .accessibilityIdentifier("pasted")
                Note(pages.about_pasteHint)
                if nothing { Note(pages.about_nothingCame) }
                if reading { Note(pages.about_reading) }
                Failure(text: failure)
                Submit(text: pages.about_read, action: read)
                    .disabled(pasted.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || reading)
                    .accessibilityIdentifier("readPasted")
            } else {
                Note(pages.about_found(waiting.count))
                ForEach(all ? waiting : Array(waiting.prefix(atFirst))) { one in
                    Toggle(
                        isOn: Binding(
                            get: { !left.contains(one.id) },
                            set: { on in if on { left.remove(one.id) } else { left.insert(one.id) } })
                    ) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(one.text).letters()
                            Note(subjectSaid(pages, one.subject ?? "other"))
                        }
                    }
                    .tint(Tint.strong)
                    .frame(minHeight: 48)
                }
                if !all && waiting.count > atFirst {
                    PillButton(text: pages.about_others(waiting.count - atFirst), fill: .quiet, height: 44) {
                        all = true
                    }
                }
                Submit(text: pages.about_keepCount(waiting.filter { !left.contains($0.id) }.count), action: keep)
            }
        }
        // Giving up the review lets go of all that was read.
        .onDisappear {
            if !answered && !self.waiting.isEmpty { graph.tell { $0.write(.answerImports(keep: false)) } }
        }
    }

    private func read() {
        guard let session = graph.session else { return }
        let text = String(pasted.prefix(pasteMost))
        nothing = false
        failure = ""
        reading = true
        Task {
            let (count, reason) = await session.bring(text)
            reading = false
            nothing = count == 0
            failure = reason.map { words.refusal[$0] ?? $0 } ?? ""
            graph.tell { $0.read(Questions.memory) }
        }
    }

    private func keep() {
        let refused = waiting.filter { left.contains($0.id) }.map { Command.answerProposal($0.id, keep: false) }
        answered = true
        graph.tell { session in
            refused.forEach { session.write($0) }
            session.write(.answerImports(keep: true))
        }
        dismiss()
    }
}
