// What the board asks of the person: a new task or a change to one, and which bot does it.
import AnarchyShared
import SwiftUI

/// Who does it, one of the bots. `none` is what choosing no bot says; without it, one has to be chosen.
private struct WhoDoes: View {
    @Environment(\.words) private var words
    let bots: [Agent]
    @Binding var chosen: String
    var none: String?

    var body: some View {
        FieldLabel(words.board_who)
        if let none {
            OptionRow(text: none, on: chosen.isEmpty) { chosen = "" }
        }
        ForEach(bots) { bot in
            OptionRow(text: bot.name, on: chosen == bot.id) {
                chosen = bot.id
            } lead: {
                BotFace(shape: bot.shape, tone: tone(bot.color), size: 32)
            }
        }
    }
}

/// `item` is the task being changed; without one it is a new one, with `title` to begin with.
struct TaskSheet: View {
    @Environment(\.words) var words
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    /// What it opened with, not what arrives while it is filled in.
    private let start: Item?
    @State var name: String
    @State var notes: String
    @State var bot: String
    @State var day: String

    init(graph: Graph, item: Item?, title: String) {
        self.graph = graph
        start = item
        _name = State(initialValue: item?.title ?? title)
        _notes = State(initialValue: item?.text ?? "")
        _bot = State(initialValue: item?.agentId ?? "")
        _day = State(initialValue: item?.day ?? "")
    }

    var body: some View {
        SheetBox(title: start == nil ? words.board_add : words.board_change) {
            FieldLabel(words.form_name)
            PillField(hint: words.form_name, text: $name)
                .accessibilityIdentifier("taskName")
                .onChange(of: name) { _, value in
                    if value.count > titleMost { name = String(value.prefix(titleMost)) }
                }
            FieldLabel(words.board_notes)
            PillField(hint: words.board_notes, text: $notes, lines: 4)
            WhoDoes(bots: graph.team.bots, chosen: $bot, none: words.board_later)
            DayField(label: words.board_when, value: $day, clearable: true)
        } foot: {
            Submit(text: words.form_save) { save() }
                .disabled(name.allSatisfy(\.isWhitespace))
                .accessibilityIdentifier("saveTask")
        }
    }

    private func save() {
        let agent = graph.team.bots.first { $0.id == bot }?.name ?? (start?.agentId != nil ? "none" : nil)
        var task: [String: Value] = [
            "title": .text(name.trimmingCharacters(in: .whitespacesAndNewlines)),
            "text": .text(notes.trimmingCharacters(in: .whitespacesAndNewlines)),
            "id": .text(start?.id ?? newId()), "version": .number(Int64(start?.version ?? 0)),
        ]
        if let agent { task["agent"] = .text(agent) }
        if day != start?.day ?? "" { task["date"] = .text(day) }
        if start == nil { task["kind"] = "task" }
        let command = Command.saveItem(task)
        graph.tell { $0.write(command) }
        dismiss()
    }
}

struct PickSheet: View {
    @Environment(\.words) var words
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let submit: String
    let picked: (Agent) -> Void
    @State var chosen = ""

    var body: some View {
        let bots = graph.team.bots
        let bot = bots.first { $0.id == chosen } ?? bots.first
        SheetBox(title: words.board_pickTitle) {
            WhoDoes(bots: bots, chosen: Binding(get: { bot?.id ?? "" }, set: { chosen = $0 }))
        } foot: {
            Submit(text: submit) {
                if let bot { picked(bot) }
                dismiss()
            }
            .disabled(bot == nil)
        }
    }
}
