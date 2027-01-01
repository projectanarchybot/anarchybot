// What an automation did and would have done (web/src/automations/RunsDialog.svelte, UndoDialog.svelte and
// PastDialog.svelte), with the way back from a run.
import AnarchyShared
import SwiftUI

/// Told one by one before the rest is asked for.
private let firstShown = 3

/// How one thing that comes back is drawn: by what was done where it is no thing.
private func lookOf(_ entry: RunEntry) -> (art: Art, tone: String) {
    if entry.itemKind == nil {
        switch entry.kind {
        case "eventAdded", "eventChanged", "eventRemoved": return (Icons.calendar, "violet")
        case "sorted": return (Icons.mail, "blue")
        case "adjusted": return (Icons.settings, "field")
        case "learned": return (Icons.sparkle, "yellow")
        default: break
        }
    }
    if entry.itemKind == "task" { return (Icons.listChecks, "blue") }
    guard let look = thingKinds[entry.itemKind ?? entry.kind] else { return (Icons.zap, "field") }
    return (look.icon, look.tone)
}

/// The latest runs of one automation, and the way back from each.
struct RunsSheet: View {
    /// The run being asked about before it is taken back.
    private struct Undoing: Identifiable {
        let run: AutomationRun
        let back: RunBack
        var id: Int64 { run.seq }
    }

    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let way: Way
    let automation: Automation
    let draft: Automation
    @State private var done: [RunBack] = []
    @State private var failure = ""
    @State private var undoing: Undoing?
    /// What was meant to come back and did not.
    @State private var stayed: [RunEntry] = []

    var body: some View {
        SheetBox(title: pages.automations_latest) {
            Text(automation.name).letters().foregroundStyle(Tint.muted)
            Failure(text: failure)
            ForEach(stayed) { Failure(text: pages.automations_notUndone($0.title)) }
            ForEach(Array(automation.runs.enumerated()), id: \.offset) { run($0.element) }
        }
        // Asked again whenever one runs or is taken back.
        .task(id: graph.team.workspace?.automationsRev) { await ask() }
        .sheet(item: $undoing) { one in
            UndoSheet(graph: graph, automationId: automation.id, at: one.run.at, back: one.back) { left in
                let expected = Set(one.back.entries.filter(\.comesBack).map(\.id))
                stayed = left.filter { expected.contains($0.id) }
                Task { await ask() }
            }
        }
    }

    private func ask() async {
        guard let session = graph.session else { return }
        let (told, reason) = await session.runsBack(automation.id)
        if let told { done = told }
        failure = reason.map { words.refusal[$0] ?? $0 } ?? ""
    }

    @ViewBuilder
    private func run(_ run: AutomationRun) -> some View {
        let back = done.first { $0.seq == run.seq }
        let undone = run.undoneAt != nil || back?.undoneAt != nil
        let how = runStateSaid(pages, run.state)
        let named = undone ? pages.automations_undone : back?.entries.first.map { didSaid(words, pages, $0) } ?? how
        let at = words.sentence(momentSaid(words, pages, run.at))
        let line = run.state == "done" || named == how ? at : "\(at): \(how)"
        HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                Text(named).letters()
                Note(line)
                if run.state == "failed" { Note(reasonSaid(words, pages, graph.team, draft, run.reason)) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if let conversation = run.conversationId {
                PillButton(text: pages.automations_open, height: 44) {
                    dismiss()
                    way.go(.chat(conversation, []))
                }
            }
        }
        if !graph.team.watches && !undone, let back, back.entries.contains(where: \.comesBack) {
            PillButton(text: pages.deeds_undo, fill: .quiet, height: 44) { undoing = Undoing(run: run, back: back) }
        }
    }
}

private struct UndoSheet: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let automationId: String
    let at: Int64
    let back: RunBack
    /// Told what stayed.
    let done: ([RunEntry]) -> Void
    @State private var failure = ""
    @State private var busy = false

    var body: some View {
        SheetBox(title: pages.automations_undoTitle(momentSaid(words, pages, at))) {
            Failure(text: failure)
            ForEach(back.entries.filter(\.comesBack)) { entry in
                let look = lookOf(entry)
                HStack(spacing: 12) {
                    Tile(art: look.art, tone: look.tone)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(backSaid(words, pages, entry)).letters(Letters.s15, .semibold)
                        if let place = heldIn(entry) { Note(place) }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 10)
                .frame(minHeight: 56)
                .background(Tint.field, in: RoundedRectangle(cornerRadius: 16))
            }
            ForEach(back.entries.filter { $0.back == "never" || $0.back == "changed" }) { entry in
                HStack(spacing: 8) {
                    Icon(art: entry.kind == "sent" ? Icons.mail : Icons.warning, ink: Tint.muted, size: 16)
                    Note(staying(entry))
                }
            }
            Submit(text: pages.deeds_undo, action: undo).disabled(busy).accessibilityIdentifier("undoRun")
            PillButton(text: words.cancel, fill: .quiet, wide: true) { dismiss() }
        }
    }

    private func heldIn(_ entry: RunEntry) -> String? {
        switch entry.itemKind {
        case "expense": pages.automations_heldIn_expense
        case "task": pages.automations_heldIn_task
        default: entry.list.map { pages.automations_inList($0) }
        }
    }

    private func staying(_ entry: RunEntry) -> String {
        if entry.back == "changed" { return pages.automations_changedStays(entry.title) }
        if entry.kind == "sent" { return pages.automations_sentStays(entry.title) }
        return pages.automations_stays(didSaid(words, pages, entry))
    }

    private func undo() {
        guard let session = graph.session else { return }
        busy = true
        Task {
            let (left, reason) = await session.undo(automationId, run: back.seq)
            busy = false
            guard let left else {
                failure = reason.map { words.refusal[$0] ?? $0 } ?? ""
                return
            }
            done(left)
            dismiss()
        }
    }
}

/// What a plan would have done with the events of the last 30 days.
struct PastSheet: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    let graph: Graph
    let plan: Value
    /// Nothing where no condition can be said.
    let condition: (() -> Void)?
    @State private var past: AutomationPast?
    @State private var failure = ""
    @State private var all = false

    var body: some View {
        SheetBox(title: pages.automations_pastTitle) {
            Failure(text: failure)
            if let past {
                Text(pages.automations_pastCount(past.would))
                    .letters(Letters.s18, .semibold)
                    .accessibilityIdentifier("pastCount")
                if past.maybe > 0 { Note(pages.automations_pastMaybe(past.maybe)) }
                if let since = past.since { Note(pages.automations_pastSince(momentSaid(words, pages, since))) }
                // The times it would have worked, or may have: what "see them" opens.
                let matched = past.entries.filter { $0.verdict != "no" }
                let rows = all ? matched : Array(past.entries.prefix(firstShown))
                ForEach(Array(rows.enumerated()), id: \.offset) { row($0.element) }
                if !all && matched.count > rows.filter({ $0.verdict != "no" }).count {
                    PillButton(text: pages.automations_seeAll(matched.count), wide: true) { all = true }
                }
            }
            if let condition {
                PillButton(text: pages.automations_changeCondition, fill: .quiet, wide: true, action: condition)
            }
        }
        .task {
            guard let session = graph.session else { return }
            let (told, reason) = await session.past(plan)
            past = told
            failure = reason.map { words.refusal[$0] ?? $0 } ?? ""
        }
    }

    private func row(_ entry: PastEntry) -> some View {
        let day = momentSaid(words, pages, entry.at)
        let untitled = pages.automations_untilDay(String(day.prefix { $0 != "," }))
        return HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 2) {
                Text(entry.title.isEmpty ? untitled : entry.title).letters(Letters.s15, .medium).lineLimit(1)
                Note(words.sentence(day))
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            switch entry.verdict {
            case "would": Tag(pages.automations_verdicts_would, ink: inkOf("green"))
            case "maybe": Tag(pages.automations_verdicts_maybe, ink: inkOf("yellow"))
            default: Tag(pages.automations_verdicts_no)
            }
        }
        .frame(minHeight: 56)
    }
}
