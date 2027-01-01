// The flows on a phone (web/src/flows): those there are, what runs first, the ready ones and one flow as a
// list from top to bottom, the panel of a step under it. A phone has no room for the path.
import AnarchyShared
import SwiftUI

private let whenMost = 120
/// A step of the person in the choice of who does it.
private let you = "you"

extension TeamState {
    /// The flows as the server has them, with what still waits to be sent.
    var flows: [SavedFlow]? {
        answer(Questions.flows)?.after(writes)
    }
}

struct FlowsScreen: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    let graph: Graph
    let way: Way

    private func runOf(_ flow: SavedFlow) -> FlowRun? {
        graph.team.workspace?.runs.first { $0.flowId == flow.id && $0.state == "running" }
    }

    var body: some View {
        let team = graph.team
        let botless = team.bots.isEmpty
        VStack(spacing: 0) {
            Header(title: words.apps["fluxos"] ?? "") {
                if !team.watches && !botless {
                    AddButton(label: pages.flows_add) { open("new") }.accessibilityIdentifier("addFlow")
                }
            }
            Listing(graph: graph, spacing: 10) {
                if let flows = team.flows {
                    if flows.isEmpty {
                        Text(botless ? words.noBot_title : pages.flows_none).letters().foregroundStyle(Tint.muted)
                    }
                    // What is going on comes first, then what waits for the person.
                    let rank = { (flow: SavedFlow) in runOf(flow).map { $0.waiting ? 1 : 0 } ?? 2 }
                    ForEach(flows.sorted { rank($0) < rank($1) }) { card($0) }
                    if !team.watches && !botless { examples }
                }
            }
        }
        .task(id: team.workspace?.flowsRev) {
            graph.tell {
                $0.read(Questions.flows)
                $0.read(Questions.routines)
            }
        }
    }

    private func open(_ arg: String) {
        way.go(.form("fluxos", arg))
    }

    private func card(_ flow: SavedFlow) -> some View {
        let run = runOf(flow)
        let routine = graph.team.routines?.list.first { $0.flowId == flow.id && $0.on }
        let waits = flow.steps.filter(\.wait).count
        let more = routine.map { pages.flows_byRoutine($0.name) } ?? (waits > 0 ? pages.flows_waits(waits) : "")
        let steps = pages.flows_steps(flow.steps.count)
        var seen: Set<String> = []
        let bots = flow.steps.compactMap(\.agentId).filter { !$0.isEmpty && seen.insert($0).inserted }
        return Button {
            open(flow.id)
        } label: {
            Card(radius: 20) {
                HStack(spacing: 14) {
                    HStack(spacing: -6) {
                        ForEach(bots, id: \.self) { id in
                            let bot = graph.team.agent(id)
                            BotFace(shape: bot.shape, tone: tone(bot.color), size: 32)
                        }
                    }
                    VStack(alignment: .leading, spacing: 2) {
                        Text(flow.name).letters(Letters.s15, .semibold).lineLimit(2)
                        Text(more.isEmpty ? steps : "\(steps), \(more)")
                            .letters(Letters.s13)
                            .foregroundStyle(Tint.muted)
                            .lineLimit(2)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    ending(flow, run, routine)
                }
                .frame(minHeight: 50)
            }
        }
        .buttonStyle(.plain)
    }

    @ViewBuilder
    private func ending(_ flow: SavedFlow, _ run: FlowRun?, _ routine: Routine?) -> some View {
        if flow.proposed {
            Tag(pages.flows_proposed, ink: inkOf("blue"))
        } else if run?.waiting == true {
            Tag(pages.flows_waiting, ink: inkOf("orange"))
        } else if let run {
            let progress = progressOf(run)
            HStack(spacing: 6) {
                Circle().fill(Tint.green).frame(width: 8, height: 8)
                Text(pages.flows_atStep(progress.at, progress.of))
                    .letters(Letters.s13, .medium)
                    .foregroundStyle(inkOf("green"))
            }
        } else if let routine {
            Note(standing(words, pages, routine).said)
        }
    }

    @ViewBuilder
    private var examples: some View {
        Title(pages.flows_examplesTitle, size: Letters.s16).padding(.top, 6)
        Examples(
            examples: flowExamples.indices.map { at in
                Example(
                    id: String(at), name: sampleWords(pages, at).name,
                    detail: pages.flows_steps(flowExamples[at].bots.count), color: flowExamples[at].color)
            }
        ) { open("new:\($0)") }
    }
}

struct FlowScreen: View {
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let way: Way
    /// The flow, or `new`, or `new:` with the place of a ready one.
    let arg: String
    @State private var opened: SavedFlow?

    var body: some View {
        let flows = graph.team.flows
        Group {
            if let flows, let opened {
                FlowFields(graph: graph, way: way, flows: flows, opened: opened)
            } else {
                VStack {
                    Header(title: "")
                    ProgressView()
                    Spacer()
                }
            }
        }
        .task(id: flows != nil) {
            guard opened == nil else { return }
            let parts = arg.split(separator: ":").map(String.init)
            if parts.first == "new" {
                opened = newFlow(newId(), ready: parts.count > 1 ? Int(parts[1]) : nil, pages)
            } else if let found = flows?.first(where: { $0.id == arg }) {
                opened = found
            } else if flows != nil {
                // Removed here or elsewhere.
                dismiss()
            }
            if flows == nil { graph.tell { $0.read(Questions.flows) } }
        }
    }
}

/// A step is called by its title, or else by what is to be done in it.
private func stepName(_ pages: any PageWords, _ step: PathStep, _ at: Int) -> String {
    let task = step.task.trimmingCharacters(in: .whitespacesAndNewlines)
    return step.title ?? (task.isEmpty ? pages.flows_unnamed(at + 1) : task)
}

/// What the eyes of a bot say of where its step stands.
private func faceState(_ run: String?) -> BotState {
    switch run {
    case "done": .done
    case "doing": .working
    case "waiting": .waiting
    case nil: .listening
    default: .resting
    }
}

private struct FlowFields: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let way: Way
    let flows: [SavedFlow]
    @State private var draft: SavedFlow
    /// As it was opened or last saved.
    @State private var saved: SavedFlow
    /// The step whose panel is open.
    @State private var chosen: Int?
    @State private var starting = false

    init(graph: Graph, way: Way, flows: [SavedFlow], opened: SavedFlow) {
        self.graph = graph
        self.way = way
        self.flows = flows
        var spelt = opened
        spelt.steps = spelled(opened.steps)
        _draft = State(initialValue: spelt)
        _saved = State(initialValue: spelt)
        _chosen = State(initialValue: flows.contains { $0.id == opened.id } ? nil : 0)
    }

    private var kept: SavedFlow? { flows.first { $0.id == draft.id } }
    private var proposed: Bool { kept?.proposed == true }
    private var changes: Bool { !graph.team.watches && !proposed }
    private var dirty: Bool { draft != saved }
    private var unchosen: Bool { draft.steps.contains { $0.agentId == "" } }
    private var ready: Bool { !unchosen && !draft.name.trimmingCharacters(in: .whitespaces).isEmpty }

    /// What was changed here is not what is running.
    private var running: FlowRun? {
        graph.team.workspace?.runs.first {
            $0.flowId == draft.id && $0.state == "running" && !dirty && $0.steps.count == draft.steps.count
        }
    }

    var body: some View {
        SideForm(
            way: way, nameLabel: pages.flows_name, name: $draft.name, dirty: dirty, blocked: !ready,
            failure: graph.team.denied.map { words.refusal[$0] ?? $0 } ?? "", takesPart: changes, save: save,
            run: ready ? (pages.flows_runNow, runNow) : nil,
            removal: kept.map { one in
                Removal(name: one.name, text: pages.flows_removeText, confirmed: remove)
            }
        ) {
            if proposed && !graph.team.watches {
                Note(pages.flows_proposedNote)
                HStack(spacing: 8) {
                    PillButton(text: pages.flows_refuse, wide: true, action: remove)
                    PillButton(text: pages.flows_accept, fill: .strong, wide: true) {
                        let command = Command.acceptFlow(draft.id)
                        graph.tell {
                            $0.write(command)
                            $0.read(Questions.flows)
                        }
                    }
                }
            }
            ForEach(draft.steps.indices, id: \.self) { at in
                node(at)
                ways(at)
                if chosen == at { panel(at) }
            }
            if changes && draft.steps.count < mostSteps {
                PillButton(text: pages.flows_more, wide: true) {
                    let after = chosen ?? draft.steps.count - 1
                    draft.steps = addStep(draft.steps, after: after, PathStep(agentId: ""))
                    chosen = after + 1
                }
            }
        }
        .sheet(isPresented: $starting) { RunSheet(graph: graph, way: way, id: draft.id) }
    }

    private func save() {
        draft.name = draft.name.trimmingCharacters(in: .whitespaces)
        saved = draft
        let put = Command.putFlow(draft.id, name: draft.name, steps: stepValues(written(draft.steps)))
        graph.tell {
            $0.write(put)
            $0.read(Questions.flows)
        }
    }

    private func remove() {
        let command = Command.removeFlow(draft.id)
        graph.tell { $0.write(command) }
        dismiss()
    }

    private func runNow() {
        if dirty || kept == nil { save() }
        starting = true
    }

    /// The ways out of a step that has more than one, each with what leads there.
    @ViewBuilder
    private func ways(_ at: Int) -> some View {
        let out = draft.steps.indices.contains(at) ? draft.steps[at].ways ?? [] : []
        if out.count > 1 {
            ForEach(Array(out.enumerated()), id: \.offset) { _, one in
                if draft.steps.indices.contains(one.to) {
                    Note("\(one.condition ?? ""): \(stepName(pages, draft.steps[one.to], one.to))")
                }
            }
        }
    }

    /// One step of the list: who does it, what it is and how it stands.
    @ViewBuilder
    private func node(_ at: Int) -> some View {
        if draft.steps.indices.contains(at) {
            let step = draft.steps[at]
            let run = running.flatMap { $0.steps.indices.contains(at) ? $0.steps[at] : nil }
            let bot = step.agentId.flatMap { $0.isEmpty ? nil : graph.team.agent($0) }
            Button {
                chosen = chosen == at ? nil : at
            } label: {
                Card(edge: chosen == at ? Tint.blue : Tint.line) {
                    HStack(spacing: 10) {
                        if let bot {
                            BotFace(shape: bot.shape, tone: tone(bot.color), size: 44, state: faceState(run?.state))
                        }
                        VStack(alignment: .leading, spacing: 2) {
                            Text(stepName(pages, step, at)).letters(Letters.s15, .semibold).lineLimit(2)
                            stands(at, step, run, bot)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .frame(minHeight: 40)
                }
            }
            .buttonStyle(.plain)
            .accessibilityAddTraits(chosen == at ? .isSelected : [])
            .accessibilityIdentifier("step-\(at)")
        }
    }

    @ViewBuilder
    private func stands(_ at: Int, _ step: PathStep, _ run: RunStep?, _ bot: Agent?) -> some View {
        // What a way says where it is one of several: the words that lead to this step.
        let led = draft.steps
            .flatMap { one in (one.ways?.count ?? 0) > 1 ? one.ways ?? [] : [] }
            .first { $0.to == at }?
            .condition
        let since = graph.team.workspace?.live
            .first { $0.conversationId == running?.conversationId && $0.activity.agentId == step.agentId }
            .flatMap { $0.activity.state == "working" ? $0.activity.since : nil }
        let who = bot?.name ?? (step.agentId == nil ? words.you : "")
        switch run?.state {
        case "done": said(pages.flows_ready, inkOf("blue"))
        case "doing":
            if let since {
                TimelineView(.periodic(from: .now, by: 1)) { _ in
                    said("\(pages.flows_doing), \(stopwatch(now() - since))", inkOf("green"))
                }
            } else {
                said(pages.flows_doing, inkOf("green"))
            }
        case "waiting": said(pages.flows_waiting, inkOf("orange"))
        case "next": said(led ?? pages.flows_queued, Tint.muted)
        case "notTaken": said(led ?? pages.flows_notTaken, Tint.muted)
        default: said(led ?? (step.wait ? pages.flows_before : who), Tint.muted)
        }
    }

    private func said(_ text: String, _ ink: Color) -> some View {
        Text(text).letters(Letters.s13, .medium).foregroundStyle(ink)
    }

    /// Changes one step, as long as it is still there and may be changed.
    private func set(_ at: Int, _ change: (inout PathStep) -> Void) {
        if changes && draft.steps.indices.contains(at) { change(&draft.steps[at]) }
    }

    @ViewBuilder
    private func panel(_ at: Int) -> some View {
        if draft.steps.indices.contains(at) {
            let step = draft.steps[at]
            let person = step.agentId == nil
            let later = draft.steps.indices.dropFirst(at + 1).map {
                (value: String($0), text: stepName(pages, draft.steps[$0], $0))
            }
            Card {
                HStack(spacing: 4) {
                    Named(pages.flows_who).frame(maxWidth: .infinity, alignment: .leading)
                    if changes && at > 0 {
                        IconButton(art: Icons.arrowUp, label: pages.flows_up, size: 44) { move(at, to: at - 1) }
                    }
                    if changes && at < draft.steps.count - 1 {
                        IconButton(art: Icons.arrowDown, label: pages.flows_down, size: 44) { move(at, to: at + 1) }
                    }
                }
                // A flow begins with a bot.
                Pick(
                    name: pages.flows_agent(at + 1),
                    options: graph.team.bots.map { (value: $0.id, text: $0.name) }
                        + (at > 0 ? [(value: you, text: words.you)] : []),
                    chosen: step.agentId ?? you
                ) { who in
                    set(at) {
                        $0.agentId = who == you ? nil : who
                        if who == you { $0.wait = false }
                    }
                }
                .accessibilityIdentifier("stepWho")
                Named(pages.flows_what)
                PillField(
                    hint: person ? pages.flows_yourPlaceholder : pages.flows_taskPlaceholder,
                    text: Binding(
                        get: { draft.steps.indices.contains(at) ? draft.steps[at].task : "" },
                        set: { task in set(at) { $0.task = task } }),
                    lines: 3
                )
                .accessibilityIdentifier("stepTask")
                if !person {
                    Named(pages.flows_beforeDoing)
                    Segmented(
                        name: pages.flows_beforeStep(at + 1),
                        options: [("ask", pages.flows_askFirst), ("straight", pages.flows_straight)],
                        chosen: step.wait ? "ask" : "straight"
                    ) { choice in set(at) { $0.wait = choice == "ask" } }
                }
                if person {
                    Note(pages.flows_yoursReceives)
                } else if let id = step.agentId, !id.isEmpty {
                    Note(pages.flows_receives(graph.team.agent(id).name))
                }
                if !later.isEmpty { leads(at, step, later) }
                if changes {
                    if (step.ways?.count ?? 0) < mostWays && draft.steps.count < mostSteps && !later.isEmpty {
                        PillButton(text: pages.flows_addWay, wide: true) {
                            draft.steps = addWay(draft.steps, from: at, PathStep(agentId: ""))
                        }
                    }
                    if draft.steps.count > 1 {
                        PillButton(text: pages.flows_takeStep, fill: .quiet) {
                            chosen = nil
                            draft.steps = removeStep(draft.steps, at)
                        }
                    }
                }
            }
        }
    }

    private func move(_ at: Int, to: Int) {
        draft.steps = swapSteps(draft.steps, at, to)
        chosen = to
    }

    /// Where the step leads: one way, or several, each with when it is taken.
    @ViewBuilder
    private func leads(_ at: Int, _ step: PathStep, _ later: [(value: String, text: String)]) -> some View {
        let out = step.ways ?? []
        Named(pages.flows_after)
        ForEach(0..<max(out.count, 1), id: \.self) { position in
            let one = out.indices.contains(position) ? out[position] : nil
            HStack(spacing: 4) {
                Pick(
                    name: pages.flows_leadsTo(position + 1),
                    options: later + (out.count < 2 ? [(value: "", text: pages.flows_end)] : []),
                    chosen: one.map { String($0.to) } ?? ""
                ) { chosenTarget in
                    let target = Int(chosenTarget)
                    set(at) { step in
                        guard let target else {
                            step.ways = []
                            return
                        }
                        if step.ways?.indices.contains(position) == true {
                            step.ways?[position].to = target
                        } else {
                            step.ways = [PathWay(to: target)]
                        }
                    }
                }
                if out.count > 1 && changes {
                    IconButton(art: Icons.trash, label: pages.flows_takeWay(position + 1), size: 44) {
                        draft.steps = removeWay(draft.steps, from: at, position)
                    }
                }
            }
            if one != nil && out.count > 1 {
                PillField(
                    hint: pages.flows_whenPlaceholder,
                    text: Binding(
                        get: { condition(at, position) },
                        set: { text in
                            set(at) { step in
                                if step.ways?.indices.contains(position) == true {
                                    step.ways?[position].condition = String(text.prefix(whenMost))
                                }
                            }
                        }))
            }
        }
    }

    private func condition(_ at: Int, _ position: Int) -> String {
        guard draft.steps.indices.contains(at), let out = draft.steps[at].ways, out.indices.contains(position)
        else { return "" }
        return out[position].condition ?? ""
    }
}

/// Asks what to run it with, and goes to the conversation where it runs.
private struct RunSheet: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let way: Way
    let id: String
    @State private var request = ""
    @State private var failure = ""
    @State private var busy = false

    private var asked: String { request.trimmingCharacters(in: .whitespacesAndNewlines) }

    var body: some View {
        SheetBox(title: pages.flows_runNow) {
            Failure(text: failure)
            Named(pages.flows_ask)
            PillField(hint: pages.flows_ask, text: $request, lines: 3).accessibilityIdentifier("flowRequest")
        } foot: {
            Submit(text: pages.flows_start, action: start).disabled(asked.isEmpty || busy)
        }
    }

    private func start() {
        guard let session = graph.session else { return }
        let conversation = newId()
        let text = asked
        busy = true
        failure = ""
        Task {
            let reason = await session.run(flow: id, in: conversation, asking: text)
            busy = false
            if let reason {
                failure = words.refusal[reason] ?? reason
            } else {
                dismiss()
                way.go(.chat(conversation, []))
            }
        }
    }
}
