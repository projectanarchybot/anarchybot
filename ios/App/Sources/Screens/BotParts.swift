// The parts of the page of a bot that say what it may do and with what it answers (web/src/agents).
import AnarchyShared
import SwiftUI

private struct Tool {
    let key: String
    let art: Art
    let tone: String
    let name: String
    let help: String
}

struct BotParts: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let way: Way
    let id: String
    @Binding var draft: Value
    let mayChange: Bool

    private var advanced: Bool { graph.team.advanced }
    private var tools: Value { draft["tools"] ?? .object([:]) }

    var body: some View {
        autonomy.disabled(!mayChange)
        if mayChange {
            TrustCards(
                graph: graph, id: id, autonomy: draft["autonomy"]?.string ?? "",
                connectors: (tools["connectors"]?.items ?? []).compactMap(\.string),
                browses: tools["browser"]?.isYes == true || tools["web"]?.isYes == true)
        }
        apps.disabled(!mayChange)
        // Only a house with more than one person has somebody to lend it to.
        if !(graph.team.workspace?.people ?? []).isEmpty {
            BotUseCard(graph: graph, id: id, name: draft["name"]?.string ?? "")
        }
        routines.disabled(!mayChange)
        DeedsCard(graph: graph, id: id)
        if advanced {
            Group {
                ModelCard(graph: graph, id: id, draft: $draft)
                if graph.team.owns { LimitCard(bot: graph.team.agent(id), draft: $draft) }
                skills
                team
            }
            .disabled(!mayChange)
        }
    }

    private var autonomy: some View {
        let names: [(value: String, text: String, help: String)] =
            advanced
            ? [
                ("read", pages.form_autonomyNames_read, pages.form_autonomyHelp_read),
                ("careful", pages.form_autonomyNames_careful, pages.form_autonomyHelp_careful),
                ("ask", pages.form_autonomyNames_ask, pages.form_autonomyHelp_ask),
                ("act", pages.form_autonomyNames_act, pages.form_autonomyHelp_act),
            ]
            : [
                ("read", pages.form_beforeNames_read, pages.form_beforeHelp_read),
                ("careful", pages.form_beforeNames_careful, pages.form_beforeHelp_careful),
                ("ask", pages.form_beforeNames_ask, pages.form_beforeHelp_ask),
                ("act", pages.form_beforeNames_act, pages.form_beforeHelp_act),
            ]
        let title = advanced ? pages.form_autonomy : pages.form_before
        let chosen = draft["autonomy"]?.string ?? ""
        return Card {
            Title(title, size: Letters.s16)
            Segmented(name: title, options: names.map { (value: $0.value, text: $0.text) }, chosen: chosen) {
                draft = draft.setting("autonomy", .text($0))
            }
            Note(names.first { $0.value == chosen }?.help ?? "")
        }
    }

    private var apps: some View {
        let all = [
            Tool(
                key: "mail", art: Icons.mail, tone: "blue", name: pages.form_toolNames_mail,
                help: pages.form_toolHelp_mail),
            Tool(
                key: "calendar", art: Icons.calendar, tone: "red", name: pages.form_toolNames_calendar,
                help: pages.form_toolHelp_calendar),
            Tool(
                key: "files", art: Icons.filePen, tone: "yellow", name: pages.form_toolNames_files,
                help: pages.form_toolHelp_files),
            Tool(
                key: "commands", art: Icons.squareTerminal, tone: "orange", name: pages.form_toolNames_commands,
                help: pages.form_toolHelp_commands),
            Tool(
                key: "web", art: Icons.globe, tone: "blue", name: pages.form_toolNames_web,
                help: pages.form_toolHelp_web),
            Tool(
                key: "browser", art: Icons.appWindow, tone: "violet", name: pages.form_toolNames_browser,
                help: pages.form_toolHelp_browser),
        ]
        // Files and commands are of who works with code, asked about with everything shown.
        let shown = all.filter { advanced || ($0.key != "files" && $0.key != "commands") }
        return Card {
            Title(advanced ? pages.form_tools : pages.form_appsUsed, size: Letters.s16)
            ForEach(shown, id: \.key) { tool in
                let missing = tool.key == "browser" && graph.team.workspace?.browser != true
                HStack(spacing: 12) {
                    Tile(art: tool.art, tone: tool.tone)
                    SwitchLine(
                        label: tool.name,
                        on: Binding(
                            get: { tools[tool.key]?.isYes == true },
                            set: { draft = draft.setting("tools", tools.setting(tool.key, .flag($0))) }),
                        help: missing ? pages.form_noBrowser : tool.help)
                }
                .disabled(missing)
            }
        }
    }

    /// What it does without being asked, with the switch of each.
    private var routines: some View {
        let listed = graph.team.routines?.list.filter { $0.agentId == id } ?? []
        return Card {
            Title(pages.form_unasked, size: Letters.s16)
            ForEach(listed, id: \.id) { routine in
                HStack(spacing: 12) {
                    Button {
                        way.go(.form("rotinas", routine.id))
                    } label: {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(routine.name).letters(Letters.s15, .semibold).lineLimit(2)
                            Note(briefWhen(words, pages, routine.when))
                        }
                        .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    Knob(label: pages.routinesPage_turn(routine.name), on: routine.on) { on in
                        var changed = routine
                        changed.on = on
                        let plan = planOf(changed)
                        graph.tell { $0.write(.putRoutine(plan)) }
                    }
                }
            }
            if !graph.team.watches {
                PillButton(text: pages.form_newUnasked, height: 44) { way.go(.form("rotinas", "new")) }
            }
        }
        .task(id: graph.team.link == .online) { graph.tell { $0.read(Questions.routines) } }
    }

    @ViewBuilder
    private var skills: some View {
        let known = (tools["skills"]?.items ?? []).compactMap(\.string)
        let listed = graph.team.answer(Questions.skills)?.skills ?? []
        VStack(alignment: .leading, spacing: 0) {
            if !listed.isEmpty {
                Card {
                    Title(pages.skills_title, size: Letters.s16)
                    ForEach(listed) { skill in
                        SwitchLine(
                            label: skill.name,
                            on: Binding(
                                get: { known.contains(skill.id) },
                                set: { on in
                                    let next = on ? known + [skill.id] : known.filter { $0 != skill.id }
                                    let list = Value.list(next.map(Value.text))
                                    draft = draft.setting("tools", tools.setting("skills", list))
                                }), help: skill.about)
                    }
                }
            }
        }
        .task(id: graph.team.link == .online) { graph.tell { $0.read(Questions.skills) } }
    }

    private var team: some View {
        let others = graph.team.bots.filter { $0.id != id }
        let team = draft["team"] ?? .object([:])
        let delegates = team["delegates"]?.isYes == true
        let ids = others.map(\.id)
        let calls = called(team, others: ids)
        var depth = deepestAsk
        if case .number(let told) = team["depth"] { depth = Int(told) }
        let set = { (next: Value) in draft = draft.setting("team", next) }
        return Card {
            Title(pages.team_title, size: Letters.s16)
            SwitchLine(
                label: pages.team_delegates,
                on: Binding(get: { delegates }, set: { set(team.setting("delegates", .flag($0 && !others.isEmpty))) }),
                help: others.isEmpty ? pages.team_alone : pages.team_delegatesHelp)
            if delegates && !others.isEmpty {
                Named(pages.team_canCall)
                ForEach(others) { other in
                    HStack(spacing: 12) {
                        BotFace(shape: other.shape, tone: tone(other.color), size: 32)
                        SwitchLine(
                            label: other.name,
                            on: Binding(
                                get: { calls.contains(other.id) },
                                set: { set(calling(team, other.id, on: $0, others: ids)) }))
                    }
                }
                Named(pages.team_depth)
                Pick(
                    name: pages.team_depth,
                    options: (1...deepestAsk).map { (value: String($0), text: pages.team_upTo($0)) },
                    chosen: String(depth)
                ) { set(team.setting("depth", .number(Int64($0) ?? Int64(deepestAsk)))) }
                Note(pages.team_depthHelp)
                Named(pages.team_fallback)
                Pick(
                    name: pages.team_fallback,
                    options: [(value: "", text: pages.team_nobody)] + others.map { (value: $0.id, text: $0.name) },
                    chosen: team["fallback"]?.string ?? ""
                ) { set(team.setting("fallback", $0.isEmpty ? nil : .text($0))) }
                Note(pages.team_fallbackHelp)
            }
        }
    }
}

/// Which program runs it, each with the mark of whose it is, and the model.
private struct ModelCard: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let id: String
    @Binding var draft: Value

    var body: some View {
        let models = graph.team.workspace?.models ?? Models()
        let model = draft["model"]?.string ?? ""
        let runner = runnerOf(engine: draft["engine"]?.string ?? "", model: model)
        let runners =
            ["claude", "codex"].map { (value: $0, text: engineNames[$0] ?? $0) }
            + models.tools.map { (value: "@\($0.id)", text: $0.name) }
        Card {
            Title(pages.form_model, size: Letters.s16)
            ForEach(runners, id: \.value) { one in
                OptionRow(
                    text: one.text, on: one.value == runner,
                    choose: { draft = running(draft, by: one.value, models: models) }
                ) {
                    BrandMark(brand: brandOf(String(one.value.drop { $0 == "@" })), size: 24) { EmptyView() }
                }
            }
            Pick(
                name: pages.form_model,
                options: modelChoices(models, runner: runner, model: model, ownChoice: pages.otherTools_ownChoice),
                chosen: model
            ) { draft = draft.setting("model", .text($0)) }
            folders
            Note(status)
        }
    }

    /// The folder it works in, among those of the projects; empty: that of the project.
    private var folders: some View {
        let chosen = draft["folder"]?.string ?? ""
        var paths = (graph.team.workspace?.projects ?? []).map(\.path) + [chosen]
        paths = paths.reduce(into: []) { kept, path in
            if !path.isEmpty && !kept.contains(path) { kept.append(path) }
        }
        return Pick(
            name: pages.form_folder,
            options: [(value: "", text: pages.form_projectFolder)] + paths.map { (value: $0, text: $0) },
            chosen: chosen
        ) { draft = draft.setting("folder", $0.isEmpty ? nil : .text($0)) }
        .accessibilityIdentifier("botFolder")
    }

    /// What it is doing, under the model it does it with.
    private var status: String {
        let working = graph.team.workspace?.live.first { $0.activity.agentId == id && $0.activity.state == "working" }
        if let working {
            let title = graph.team.workspace?.conversations.first { $0.id == working.conversationId }?.title
            return title.map { pages.form_workingIn($0) } ?? words.agentState["working"] ?? ""
        }
        return graph.team.agent(id).freeSince.map { pages.form_freeSince(words.since($0)) } ?? pages.form_free
    }
}

/// What it may consume in a month. An empty field means no limit.
private struct LimitCard: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let bot: Agent
    @Binding var draft: Value
    /// Kept as typed, so that a number half written is not rewritten under the finger.
    @State var typed = ""

    private var limit: Double? {
        switch draft["limitUsd"] {
        case .number(let value): Double(value)
        case .decimal(let value): value
        default: nil
        }
    }

    var body: some View {
        let language = words.locale.identifier
        let spent = pages.amount(bot.spentUsd, estimated: bot.spentEstimated, locale: language)
        Card {
            Title(pages.form_limit, size: Letters.s16)
            Note(pages.form_used(spent))
            PillField(hint: pages.form_noLimit, asks: pages.form_limit, text: $typed, keyboard: .decimalPad)
            HStack(spacing: 8) {
                PillButton(text: pages.form_lessLimit, height: 44) { change(stepped(limit, by: -limitStep)) }
                    .disabled(limit == nil)
                PillButton(text: pages.form_moreLimit, height: 44) { change(stepped(limit, by: limitStep)) }
            }
            if let limit, limit > 0 { Meter(part: bot.spentUsd / limit, tone: Tint.blue) }
            if (draft["model"]?.string ?? "").hasPrefix("@") { Note(pages.form_serviceCost) }
        }
        .onChange(of: limit, initial: true) {
            if read(typed) != limit { typed = limit.map(written) ?? "" }
        }
        .onChange(of: typed) {
            if read(typed) != limit { set(read(typed)) }
        }
    }

    private func read(_ text: String) -> Double? {
        centsOf(text).map { Double($0) / 100 }
    }

    private func written(_ value: Double) -> String {
        if value == value.rounded() { return String(Int(value)) }
        return typedAmount(Int64((value * 100).rounded()), language: words.locale.identifier)
    }

    private func set(_ value: Double?) {
        draft = draft.setting("limitUsd", value.map(Value.decimal))
    }

    private func change(_ value: Double?) {
        typed = value.map(written) ?? ""
        set(value)
    }
}
