// The automations on a phone (web/src/automations): those there are, each with its switch, the ready ones
// and the page of one, made or changed block by block as a sentence.
import AnarchyShared
import SwiftUI

extension TeamState {
    /// The automations as the server has them, with what still waits to be sent.
    var automations: Listed<Automation>? {
        guard var listed = answer(Questions.automations) else { return nil }
        listed.list = listed.list.after(writes)
        return listed
    }
}

struct AutomationsScreen: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    let graph: Graph
    let way: Way

    var body: some View {
        let team = graph.team
        let botless = team.bots.isEmpty
        let automations = team.automations
        VStack(spacing: 0) {
            Header(title: words.apps["automacoes"] ?? "") {
                if !team.watches && !botless {
                    AddButton(label: pages.automations_add) { open("new") }.accessibilityIdentifier("addAutomation")
                }
            }
            Listing(graph: graph, spacing: 2) {
                if let automations {
                    if automations.list.isEmpty {
                        Text(botless ? words.noBot_title : pages.automations_none)
                            .letters()
                            .foregroundStyle(Tint.muted)
                    }
                    ForEach(automations.list) { line($0) }
                    if !team.watches && !botless { examples }
                }
            }
        }
        // Asked again whenever one changes or runs.
        .task(id: team.workspace?.automationsRev) { graph.tell { $0.read(Questions.automations) } }
    }

    private func open(_ arg: String) {
        way.go(.form("automacoes", arg))
    }

    private func line(_ one: Automation) -> some View {
        let bot = graph.team.agent(one.steps.first?.agentId ?? "")
        return HStack(spacing: 12) {
            Button {
                open(one.id)
            } label: {
                HStack(spacing: 12) {
                    BotFace(shape: bot.shape, tone: tone(bot.color), size: 44, state: one.on ? .listening : .resting)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(one.name).letters(Letters.s15, .semibold).lineLimit(2)
                        Text(pages.automations_sentence(bot.name, one.steps.first?.task ?? ""))
                            .letters(Letters.s13)
                            .foregroundStyle(Tint.muted)
                            .lineLimit(2)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.leading, 8)
                .padding(.vertical, 12)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            if one.proposed {
                Tag(pages.automations_proposal, ink: inkOf("orange"))
            } else {
                Knob(label: pages.automations_turn(one.name), on: one.on) { on in
                    let command = Command.setAutomation(one.id, on: on)
                    graph.tell { $0.write(command) }
                }
                .disabled(graph.team.watches)
            }
        }
        .frame(minHeight: 76)
    }

    @ViewBuilder
    private var examples: some View {
        let names = pages.automations_examples_name
        Heading(pages.automations_examplesTitle).padding(.leading, 10).padding(.top, 20).padding(.bottom, 6)
        Examples(
            examples: names.indices.map { at in
                Example(
                    id: String(at), name: names[at],
                    detail: pages.automations_sentence(pages.automations_aBot, pages.automations_examples_does[at]),
                    color: automationExamples[at].color)
            }
        ) { open("new:\($0)") }
    }
}

struct AutomationScreen: View {
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let way: Way
    /// The automation, or `new`, or `new:` with the place of a ready one.
    let arg: String
    @State private var opened: Automation?

    var body: some View {
        let automations = graph.team.automations
        Group {
            if let automations, let opened {
                AutomationFields(graph: graph, way: way, automations: automations, opened: opened)
            } else {
                VStack {
                    Header(title: "")
                    ProgressView()
                    Spacer()
                }
            }
        }
        .task(id: automations != nil) {
            guard opened == nil else { return }
            let parts = arg.split(separator: ":").map(String.init)
            if parts.first == "new" {
                opened = newAutomation(newId(), ready: parts.count > 1 ? Int(parts[1]) : nil, pages)
            } else if let found = automations?.list.first(where: { $0.id == arg }) {
                opened = found
            } else if automations != nil {
                // Removed here or elsewhere.
                dismiss()
            }
            if automations == nil { graph.tell { $0.read(Questions.automations) } }
        }
    }
}

private struct AutomationFields: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let way: Way
    let automations: Listed<Automation>
    @State private var draft: Automation
    /// As it was opened or last saved.
    @State private var saved: Automation
    /// Told once: kept only while the form is open.
    @State private var address: CallAddress?
    @State private var failure = ""
    @State private var testedIn: String?
    @State private var showing = false
    /// The plan being looked at with what already happened.
    @State private var looked: Looked?

    private struct Looked: Identifiable {
        let id = newId()
        let plan: Value
    }

    init(graph: Graph, way: Way, automations: Listed<Automation>, opened: Automation) {
        self.graph = graph
        self.way = way
        self.automations = automations
        _draft = State(initialValue: opened)
        _saved = State(initialValue: opened)
    }

    private var automation: Automation? { automations.list.first { $0.id == draft.id } }
    private var dirty: Bool { draft != saved }
    /// Some step of an example still waits for the person to say which bot does it.
    private var unchosen: Bool { draft.steps.contains { ($0.agentId ?? "").isEmpty } }
    private var complete: Bool {
        !draft.name.trimmingCharacters(in: .whitespaces).isEmpty && !unchosen
            && draft.steps.allSatisfy { !$0.task.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
    }

    var body: some View {
        SideForm(
            way: way, nameLabel: pages.automations_name, name: $draft.name, dirty: dirty, blocked: !complete,
            failure: failure.isEmpty ? graph.team.denied.map { words.refusal[$0] ?? $0 } ?? "" : failure,
            takesPart: !graph.team.watches, save: save,
            removal: automation.map { one in
                Removal(name: one.name, text: pages.automations_removeText, confirmed: remove)
            }
        ) {
            standing
            if automation == nil && !graph.team.watches {
                WriteCard(graph: graph, what: "automation", hint: pages.write_automation, told: told, use: use)
            }
            AutomationBlocks(graph: graph, draft: $draft, own: automations)
            if draft.event == "call" {
                CallAddressPart(
                    address: address, ready: automation?.event == "call" && !dirty,
                    reachable: automations.public, make: makeAddress)
            }
            if !graph.team.watches { trying }
        }
        .sheet(isPresented: $showing) {
            if let automation { RunsSheet(graph: graph, way: way, automation: automation, draft: draft) }
        }
        .sheet(item: $looked) { one in
            // What did not happen has no condition to change.
            let change: (() -> Void)? =
                draft.missing != nil || graph.team.watches
                ? nil
                : {
                    looked = nil
                    if draft.onlyIf == nil { draft.onlyIf = Condition(kind: "sentence") }
                }
            PastSheet(graph: graph, plan: one.plan, condition: change)
        }
    }

    /// How often it ran, how the last time went and whether it waits for a yes or turned itself off.
    @ViewBuilder
    private var standing: some View {
        if let automation, automation.times > 0, let lastAt = automation.lastAt {
            Button {
                showing = true
            } label: {
                Note(pages.automations_ran(automation.times, momentSaid(words, pages, lastAt)))
                    .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
        } else {
            Note(pages.automations_never)
        }
        if let latest = automation?.runs.first, latest.state == "failed" {
            let why = reasonSaid(words, pages, graph.team, draft, latest.reason)
            Note(pages.automations_failedLast(why), ink: Tint.redInk)
        }
        if automation?.proposed == true {
            let replaces = automation?.replaces.map { " " + pages.automations_replaces($0) } ?? ""
            Text(pages.automations_proposed + replaces).letters().foregroundStyle(Tint.muted)
        }
        if let off = automation?.off {
            let said = [
                "agent": pages.automations_off_agent, "folder": pages.automations_off_folder,
                "often": pages.automations_off_often, "access": pages.automations_off_access,
            ]
            Text(said[off] ?? off).letters().foregroundStyle(Tint.redInk)
        }
        if !graph.team.watches {
            if automation?.proposed == true {
                HStack(spacing: 8) {
                    PillButton(text: pages.automations_refuse, wide: true, action: remove)
                    PillButton(text: pages.automations_accept, fill: .strong, wide: true) { turn(true) }
                }
            } else {
                SwitchLine(
                    label: pages.automations_on,
                    on: Binding(get: { automation?.on ?? draft.on }, set: { turn($0) }))
            }
        }
    }

    @ViewBuilder
    private var trying: some View {
        Text(testedIn == nil ? pages.automations_testNote : pages.automations_tested)
            .letters()
            .foregroundStyle(Tint.muted)
        if let testedIn {
            PillButton(text: pages.automations_see, fill: .quiet, height: 44) { way.go(.chat(testedIn, [])) }
        }
        PillButton(text: pages.automations_past) { looked = Looked(plan: plan(of: draft)) }
        PillButton(text: pages.automations_test, action: test).disabled(unchosen)
    }

    /// The switch of one that exists takes effect at once; of a new one, when it is saved.
    private func turn(_ on: Bool) {
        guard let automation else {
            draft.on = on
            return
        }
        let command = Command.setAutomation(automation.id, on: on)
        graph.tell {
            $0.write(command)
            $0.read(Questions.automations)
        }
    }

    private func save() {
        var made = draft
        made.name = made.name.trimmingCharacters(in: .whitespaces)
        made.on = automation?.on ?? draft.on
        let needsAddress = made.event == "call" && (automation == nil || saved.event != "call")
        draft = made
        saved = made
        failure = ""
        let put = Command.putAutomation(plan(of: made))
        graph.tell {
            $0.write(put)
            $0.read(Questions.automations)
        }
        if needsAddress { makeAddress() }
    }

    private func remove() {
        let command = Command.removeAutomation(draft.id)
        graph.tell { $0.write(command) }
        dismiss()
    }

    private func test() {
        guard let session = graph.session else { return }
        let conversation = newId()
        let sent = plan(of: draft)
        testedIn = nil
        failure = ""
        Task {
            if let reason = await session.test(sent, in: conversation) {
                failure = words.refusal[reason] ?? reason
            } else {
                testedIn = conversation
            }
        }
    }

    private func makeAddress() {
        guard let session = graph.session else { return }
        let id = draft.id
        Task {
            let (made, reason) = await session.callAddress(id)
            address = made
            failure = reason.map { words.refusal[$0] ?? $0 } ?? ""
        }
    }

    /// What a sentence made an automation of, as it is read before being used.
    private func told(_ form: Value) -> Told? {
        guard let read = form["plan"]?.read(Automation.self) else { return nil }
        let said = eventSaid(pages, read.event)
        return Told(
            agentId: read.steps.first?.agentId ?? "",
            line: "\(said.lead) \(said.word)".trimmingCharacters(in: .whitespaces), does: read.name)
    }

    private func use(_ form: Value) {
        guard var read = form["plan"]?.read(Automation.self) else { return }
        read.id = draft.id
        draft = read
    }
}

/// Why a run failed: only the reasons that have words of their own.
func reasonSaid(
    _ words: any Words, _ pages: any PageWords, _ team: TeamState, _ draft: Automation, _ reason: String?
) -> String {
    let bot = team.agent(draft.steps.first?.agentId ?? "")
    let engine = ["claude": "Claude", "codex": "Codex"][bot.engine] ?? ""
    return switch reason {
    case "signedOut": words.pill_failure_signedOut(engine)
    case "quotaExceeded": words.pill_failure_quotaExceeded()
    case "overloaded": words.pill_failure_overloaded()
    case "contextFull": words.pill_failure_contextFull()
    case "serverStopped": words.pill_failure_serverStopped()
    case "silent": words.pill_failure_silent()
    case "unasked": words.pill_failure_unasked()
    default: pages.automations_unknownReason
    }
}
