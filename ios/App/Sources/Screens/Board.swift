// The board on a phone: one column at a time, the cards, and what each may do (web/src/board).
import AnarchyShared
import SwiftUI

/// What a bot is shown doing on the card of a column.
private let faces: [String: BotState] = ["todo": .resting, "doing": .working, "waiting": .waiting, "done": .done]

private func columnInk(_ stage: String) -> Color {
    switch stage {
    case "doing": Tint.greenInk
    case "waiting": Tint.orangeInk
    case "done": Tint.blueInk
    default: Tint.ink
    }
}

/// Which sheet of the board is open.
enum BoardSheet: Identifiable {
    /// Nothing for a new task, which an example may begin.
    case editing(String?, String)
    case menu(String)
    case removing(String)
    /// Who does it; with `start`, it begins once given.
    case picking(String, start: Bool)

    var id: String {
        switch self {
        case .editing(let id, _): "editing \(id ?? "")"
        case .menu(let id): "menu \(id)"
        case .removing(let id): "removing \(id)"
        case .picking(let id, let start): "picking \(id) \(start)"
        }
    }
}

struct BoardScreen: View {
    @Environment(\.words) var words
    let graph: Graph
    let way: Way
    @State var chosen: String?
    @State var open: BoardSheet?
    /// A card that comes back by itself is not started from here.
    @State var repeats = false

    var body: some View {
        let team = graph.team
        let week = startOfWeek()
        let questions = stages.map { Questions.cards($0, since: $0 == "done" ? week : nil) }
        let cards = team.things(questions)
        let line = team.line
        let columns = Dictionary(grouping: cards) { $0.stage ?? "todo" }
        let stage = chosen ?? (columns["waiting"] == nil ? "todo" : "waiting")
        let known = questions.allSatisfy { team.answer($0) != nil }
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                Title(words.apps["quadro"] ?? "").frame(maxWidth: .infinity, alignment: .leading)
                // Whoever only reads adds nothing.
                if !team.watches {
                    AddButton(label: words.board_add) { open = .editing(nil, "") }.accessibilityIdentifier("addTask")
                }
            }
            .padding(EdgeInsets(top: 12, leading: 16, bottom: 10, trailing: 16))
            VStack(alignment: .leading, spacing: 14) {
                Offline(graph: graph)
                Failure(
                    text: repeats ? words.board_repeats : team.denied.map { words.refusal[$0] ?? $0 } ?? "")
                counters(columns, stage)
                Text(words.board_hints[stage] ?? "").letters().foregroundStyle(Tint.muted)
            }
            .padding(.horizontal, 16)
            ScrollView {
                LazyVStack(spacing: 14) {
                    ForEach(columns[stage] ?? []) { item in
                        BoardCard(
                            graph: graph, way: way, item: item, place: line.firstIndex(of: item.id),
                            press: press(item)
                        ) { open = .picking(item.id, start: false) }
                    }
                    // A board with nothing at all shows how to begin, once it is known that it has nothing.
                    if known && cards.isEmpty && !team.watches && stage == "todo" { begin }
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
            }
            .accessibilityIdentifier("board")
            Tabs(way: way, waiting: team.workspace?.requests.count ?? 0)
        }
        .task(id: team.workspace?.itemsRev) {
            graph.tell { session in
                for question in questions { session.read(question) }
                session.read(Questions.line)
            }
        }
        .sheet(item: $open) { sheet($0, cards, columns, line) }
    }

    private func press(_ item: Item) -> (() -> Void)? {
        if !graph.team.watches { return { open = .menu(item.id) } }
        return item.conversationId.map { id in { way.go(.chat(id, [])) } }
    }

    private func counters(_ columns: [String: [Item]], _ stage: String) -> some View {
        HStack(spacing: 6) {
            ForEach(stages, id: \.self) { one in
                let on = one == stage
                Button {
                    chosen = one
                } label: {
                    VStack(spacing: 0) {
                        Text(String(columns[one]?.count ?? 0))
                            .letters(Letters.s18, .semibold)
                            .foregroundStyle(on ? columnInk(one) : Tint.ink)
                        Text(words.board_short[one] ?? "")
                            .letters(Letters.s12, .medium)
                            .foregroundStyle(on ? columnInk(one) : Tint.muted)
                            .lineLimit(1)
                            .minimumScaleFactor(0.7)
                    }
                    .frame(maxWidth: .infinity, minHeight: 56)
                    .modifier(Counter(stage: one, on: on))
                    .contentShape(RoundedRectangle(cornerRadius: 18))
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(on ? .isSelected : [])
                .accessibilityIdentifier("column-\(one)")
                .accessibilityShowsLargeContentViewer()
            }
        }
        .dynamicTypeSize(...DynamicTypeSize.accessibility1)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(words.board_columnsName)
    }

    private var begin: some View {
        VStack(spacing: 14) {
            if graph.team.bots.isEmpty { NoBot(way: way) }
            ForEach(words.board_examples, id: \.self) { title in
                Card(radius: 20) {
                    HStack(spacing: 12) {
                        Text(title).letters(Letters.s15, .medium).frame(maxWidth: .infinity, alignment: .leading)
                        PillButton(text: words.use, height: 44) { open = .editing(nil, title) }
                            .accessibilityLabel(words.useNamed(title))
                    }
                }
            }
        }
    }

    @ViewBuilder
    private func sheet(_ open: BoardSheet, _ cards: [Item], _ columns: [String: [Item]], _ line: [String]) -> some View
    {
        switch open {
        case .editing(let id, let example):
            TaskSheet(graph: graph, item: cards.first { $0.id == id }, title: example)
        case .menu(let id):
            if let item = cards.first(where: { $0.id == id }) {
                ChoiceSheet(title: item.title, choices: choices(item, columns[item.stage ?? "todo"] ?? [], line))
            }
        case .removing(let id):
            if let item = cards.first(where: { $0.id == id }) {
                Confirm(
                    title: words.form_removeTitle(item.title), text: words.board_removeText,
                    confirm: words.form_removeConfirm(item.title)
                ) { send(.removeItem(item.id)) }
            }
        case .picking(let id, let start):
            if let item = cards.first(where: { $0.id == id }) {
                PickSheet(graph: graph, submit: start ? words.board_start : words.board_choose) { bot in
                    let given = Command.saveItem([
                        "id": .text(item.id), "agent": .text(bot.name), "version": .number(Int64(item.version)),
                    ])
                    send(given)
                    if start { send(.startItem(item.id)) }
                }
            }
        }
    }

    private func send(_ command: Command) {
        graph.tell { $0.write(command) }
    }

    private func start(_ item: Item) {
        repeats = item.repeat != nil
        if repeats { return }
        if item.agentId == nil {
            open = .picking(item.id, start: true)
        } else {
            send(.startItem(item.id))
        }
    }

    private func choices(_ item: Item, _ column: [Item], _ line: [String]) -> [Choice] {
        let at = column.firstIndex { $0.id == item.id } ?? 0
        let stage = item.stage ?? "todo"
        let project = graph.team.workspace?.project?.id
        let move = { (to: String, before: String?) in send(.moveItem(item.id, to: to, before: before)) }
        let lineUp = { (ids: [String]) in
            if let project { send(.lineUp(project, ids)) }
        }
        var found: [Choice] = []
        if !item.withBot { found.append(Choice(name: words.board_start) { start(item) }) }
        if item.withBot { found.append(Choice(name: words.board_stopBack) { move("todo", nil) }) }
        if stage != "done" {
            let name = item.withBot ? words.board_stopFinish : words.board_finish
            found.append(Choice(name: name) { move("done", nil) })
        }
        if stage == "done" { found.append(Choice(name: words.board_back) { move("todo", nil) }) }
        // One place up or down: ahead of the one above, or of the one after the next.
        if at > 0 { found.append(Choice(name: words.board_up) { move(stage, column[at - 1].id) }) }
        if at < column.count - 1 {
            let before = at + 2 < column.count ? column[at + 2].id : nil
            found.append(Choice(name: words.board_down) { move(stage, before) })
        }
        if !item.withBot {
            found.append(
                Choice(name: words.board_pick) {
                    repeats = item.repeat != nil
                    if !repeats { open = .picking(item.id, start: false) }
                })
        }
        if line.contains(item.id) {
            found.append(Choice(name: words.teamCare_unline) { lineUp(line.filter { $0 != item.id }) })
        } else if stage == "todo" && item.agentId != nil && item.repeat == nil {
            found.append(Choice(name: words.teamCare_line) { lineUp(line + [item.id]) })
        }
        if let conversationId = item.conversationId {
            found.append(Choice(name: words.board_open) { way.go(.chat(conversationId, [])) })
        }
        found.append(Choice(name: words.board_change) { open = .editing(item.id, "") })
        // A card a bot is on is stopped first.
        if !item.withBot {
            found.append(Choice(name: words.board_remove, danger: true) { open = .removing(item.id) })
        }
        return found
    }
}

/// The counter of a column, marked while its cards are on screen (web/src/board/look.ts).
private struct Counter: ViewModifier {
    let stage: String
    let on: Bool

    func body(content: Content) -> some View {
        let (edge, fill): (Color, Color) =
            if !on {
                (Tint.line, Tint.panel)
            } else {
                switch stage {
                case "doing": (Tint.green, Tint.greenSoft)
                case "waiting": (Tint.orange, Tint.orangeSoft)
                case "done": (Tint.blue, Tint.blueSoft)
                default: (Tint.outline, Tint.field)
                }
            }
        let shape = RoundedRectangle(cornerRadius: 18)
        content.background(fill, in: shape).overlay(shape.strokeBorder(edge, lineWidth: on ? 1.5 : 1))
    }
}

private struct BoardCard: View {
    @Environment(\.words) private var words
    @Environment(\.locale) private var locale
    let graph: Graph
    let way: Way
    let item: Item
    /// Where it waits among those that begin one after the other.
    let place: Int?
    let press: (() -> Void)?
    let pick: () -> Void

    var body: some View {
        let team = graph.team
        let stage = item.stage ?? "todo"
        let face = faces[stage] ?? .resting
        let agent = item.agentId.map { team.agent($0) }
        let doing = team.workspace?.live.first {
            $0.conversationId == item.conversationId && $0.activity.agentId == item.agentId
        }?.activity
        let request =
            stage == "waiting"
            ? team.workspace?.requests.first { $0.conversationId == item.conversationId } : nil
        let line =
            switch stage {
            case "todo" where place == 1: words.teamCare_next
            case "todo" where place != nil: words.teamCare_inLine((place ?? 0) + 1)
            case "doing": (doing?.state == "working" ? doing?.step.map { words.doing($0) } : nil) ?? item.text
            case "waiting": request.map { $0.approval.reason ?? words.request($0.approval.kind) } ?? item.text
            default: ""
            }
        let under = line.isEmpty ? agent?.name ?? "" : line
        VStack(alignment: .leading, spacing: 12) {
            Button {
                press?()
            } label: {
                HStack(spacing: 12) {
                    if let agent {
                        BotFace(shape: agent.shape, tone: tone(agent.color), size: 44, state: face)
                    } else {
                        Icon(art: Icons.plus, ink: Tint.muted, size: 16)
                            .frame(width: 44, height: 44)
                            .overlay(Circle().strokeBorder(Tint.outline))
                    }
                    VStack(alignment: .leading, spacing: 0) {
                        Text(item.title).letters(Letters.s16, .semibold).lineLimit(1)
                        if !under.isEmpty {
                            Text(under).letters(Letters.s13).foregroundStyle(stateInk(face)).lineLimit(1)
                        } else if team.watches || item.withBot {
                            Text(words.board_nobody).letters(Letters.s13).foregroundStyle(Tint.muted)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    time(stage, doing)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(press == nil)
            if under.isEmpty && !team.watches && !item.withBot {
                PillButton(text: words.board_pick, fill: .quiet, height: 44, action: pick)
            }
            if let progress = item.progress {
                Segments(done: progress.done, total: progress.total, tone: Tint.green)
            }
            if let request, !team.watches {
                Answers(graph: graph, approval: request.approval, forGood: false) {
                    way.go(.chat(request.conversationId, [request.agentId]))
                }
            }
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .boxed(radius: 22, edge: stage == "waiting" ? Tint.orange : Tint.line, shade: 0.06)
    }

    @ViewBuilder
    private func time(_ stage: String, _ doing: Activity?) -> some View {
        if stage == "done", let done = item.doneAt {
            said(words.finishedAt(done))
        } else if stage == "todo", let day = item.day {
            said(words.dayFor(day))
        } else if stage == "doing", doing?.state == "working", let since = doing?.since {
            TimelineView(.periodic(from: .now, by: 1)) { _ in said(stopwatch(now() - since)) }
        }
    }

    private func said(_ text: String) -> some View {
        Text(text).letters(Letters.s13).foregroundStyle(Tint.muted)
    }
}

/// Where a bot is needed and there is none: every one of them is made by the person.
struct NoBot: View {
    @Environment(\.words) var words
    let way: Way

    var body: some View {
        Card {
            Text(words.noBot_title).letters(Letters.s18, .semibold)
            Text(words.noBot_note).letters(Letters.s15).foregroundStyle(Tint.muted)
            PillButton(text: words.createBot, fill: .strong, wide: true) { way.go(.newBot) }
                .accessibilityIdentifier("newBot")
        }
    }
}
