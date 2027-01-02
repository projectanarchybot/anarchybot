// The bots and the page of one (web/src/agents): its look, its name, what it does, how it talks, what it may
// do on its own, what it may use and who it may ask. What looks after it is on its ⋯ (web/src/care).
import AnarchyShared
import SwiftUI

struct BotsScreen: View {
    @Environment(\.words) var words
    let graph: Graph
    let way: Way

    var body: some View {
        let team = graph.team
        VStack(spacing: 0) {
            Header(title: words.apps["agentes"] ?? "") {
                if !team.watches {
                    AddButton(label: words.form_newAgent) { way.go(.newBot) }.accessibilityIdentifier("addBot")
                }
            }
            Listing(graph: graph, spacing: 10) { BotCards(graph: graph, way: way) }
        }
    }
}

/// Each bot with its face and what it does, which leads to its page; with none, the way to the first. Goes
/// inside a lazy stack.
struct BotCards: View {
    @Environment(\.words) var words
    let graph: Graph
    let way: Way

    var body: some View {
        let team = graph.team
        if team.workspace == nil {
            ProgressView().frame(maxWidth: .infinity)
        } else if team.bots.isEmpty {
            // A server comes with no bot: the empty list leads to the first.
            Text(words.app_noBots).letters().foregroundStyle(Tint.muted)
            if !team.watches {
                PillButton(text: words.createBot, fill: .strong, height: 52, wide: true) { way.go(.newBot) }
                    .accessibilityIdentifier("firstBot")
            }
        }
        ForEach(team.bots) { bot in
            Button {
                way.go(.form("agentes", bot.id))
            } label: {
                Card {
                    Faced(bot: bot) {
                        Text(bot.name).letters(Letters.s15, .semibold).lineLimit(1)
                        if !bot.role.isEmpty {
                            Text(bot.role).letters(Letters.s13).foregroundStyle(Tint.muted).lineLimit(2)
                        }
                    }
                }
            }
            .buttonStyle(.plain)
        }
    }
}

struct BotScreen: View {
    let graph: Graph
    let way: Way
    let id: String

    var body: some View {
        let profile = graph.team.answer(Questions.profile(id))
        OnePage(
            from: profile, ask: ask, begin: { profile },
            content: { BotFields(graph: graph, way: way, id: id, told: $0, opened: $1) }
        )
        // What was kept may be old: it is asked again while it shows.
        .task(id: graph.team.link == .online) { ask() }
    }

    private func ask() {
        graph.tell { $0.read(Questions.profile(id)) }
    }
}

private struct BotFields: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let way: Way
    let id: String
    /// The profile as the server has it now.
    let told: Value
    @State var draft: Value
    @State var kept: Value
    /// The way of talking chosen, when one was; it is of the person and only the assistant has it.
    @State var talk: String?
    @State var saved = false
    @State var sending = false
    @State var failed = ""
    @State var caring = false
    @State var retiring = false
    @State var copying = false
    @State var sendingTeam = false
    @State var tab = "profile"

    init(graph: Graph, way: Way, id: String, told: Value, opened: Value) {
        self.graph = graph
        self.way = way
        self.id = id
        self.told = told
        _draft = State(initialValue: opened)
        _kept = State(initialValue: opened)
    }

    private var bot: Agent { graph.team.agent(id) }
    private var mayChange: Bool { !graph.team.watches && !bot.useOnly }
    private var assistant: Bool { id == graph.team.assistantId }
    private var persona: Value? { assistant ? graph.team.answer(Questions.persona) : nil }
    private var chosenTalk: String { talk ?? talkOf(persona?["length"]?.string ?? "") }
    private var talked: Bool { persona.map { chosenTalk != talkOf($0["length"]?.string ?? "") } == true }
    private var dirty: Bool { draft != kept || talked }
    /// Who may go in the file of the team.
    private var team: [Agent] { graph.team.bots.filter { !$0.retired && !$0.useOnly } }
    /// Only of one that made something is there a second tab.
    private var made: Bool { graph.team.answer(Questions.madeBy(id))?.isEmpty == false }

    var body: some View {
        SideForm(
            way: way, nameLabel: words.form_name, name: text("name"), dirty: dirty,
            blocked: text("name").wrappedValue.allSatisfy(\.isWhitespace) || !dirty || sending,
            failure: failed.isEmpty ? words.refused(graph.team.denied) : failed, takesPart: mayChange, save: save,
            removal: Removal(name: bot.name, text: pages.form_removeText, confirmed: remove)
        ) {
            top
            if made {
                Segmented(
                    name: pages.livePages_tabs_label,
                    options: [
                        (value: "profile", text: pages.livePages_tabs_profile),
                        (value: "made", text: pages.livePages_tabs_made),
                    ], chosen: tab
                ) { tab = $0 }
                .accessibilityIdentifier("botTabs")
            }
            if made && tab == "made" {
                MadeList(graph: graph, way: way, id: id)
            } else {
                head
                BotParts(graph: graph, way: way, id: id, draft: $draft, mayChange: mayChange)
                if saved && !dirty { Note(pages.form_saved) }
            }
        }
        .onChange(of: told) {
            // What was typed stays; what was not is what the server has now.
            if draft == kept { draft = told }
            kept = told
        }
        .task(id: assistant) { if assistant { graph.tell { $0.read(Questions.persona) } } }
        .task(id: graph.team.workspace?.pagesRev) { graph.tell { $0.read(Questions.madeBy(id)) } }
        .sheet(isPresented: $copying) {
            CopySheet(graph: graph, bot: bot) { way.go(.form("agentes", $0)) }
        }
        .sheet(isPresented: $sendingTeam) { TeamSheet(graph: graph, team: team) }
        .sheet(isPresented: $caring) { ChoiceSheet(title: bot.name, choices: care) }
        .sheet(isPresented: $retiring) { RetireSheet(graph: graph, bot: bot, retire: retire) }
    }

    @ViewBuilder
    private var top: some View {
        if !graph.team.watches {
            HStack(spacing: 8) {
                PillButton(text: pages.form_talkToIt, fill: .strong, height: 44) {
                    let latest = graph.team.workspace?.conversations.first { $0.agentIds == [id] }
                    way.go(.chat(latest?.id, [id]))
                }
                Spacer()
                if mayChange {
                    IconButton(art: Icons.ellipsis, label: pages.teamCare_more, size: 44) { caring = true }
                        .accessibilityIdentifier("botCare")
                }
            }
        }
    }

    @ViewBuilder
    private var head: some View {
        HStack(spacing: 16) {
            BotFace(
                shape: text("shape").wrappedValue, tone: tone(text("color").wrappedValue), size: 64,
                state: graph.team.stateOf(id, now: now()))
            VStack(alignment: .leading, spacing: 2) {
                Title(text("name").wrappedValue.isEmpty ? pages.form_newAgent : text("name").wrappedValue)
                if !text("role").wrappedValue.isEmpty {
                    Text(text("role").wrappedValue).letters().foregroundStyle(Tint.muted).lineLimit(2)
                }
            }
        }
        .accessibilityElement(children: .combine)
        Card {
            BotFace(
                shape: text("shape").wrappedValue, tone: tone(text("color").wrappedValue), size: 148,
                state: .listening
            )
            .frame(maxWidth: .infinity)
            .accessibilityHidden(true)
            LookPicker(shape: text("shape"), color: text("color"))
        }
        .disabled(!mayChange)
        if graph.team.advanced {
            Named(pages.form_role)
            PillField(hint: pages.form_rolePlaceholder, asks: pages.form_role, text: text("role"))
                .disabled(!mayChange)
        }
        Named(graph.team.advanced ? pages.form_instructions : words.form_does)
        PillField(hint: pages.form_instructionsPlaceholder, asks: words.form_does, text: text("instructions"), lines: 6)
            .disabled(!mayChange)
            .accessibilityIdentifier("botDoes")
        Note(pages.form_doesHelp)
        if persona != nil { talking }
        if graph.team.workspace?.voice == "on" {
            VoicePick(graph: graph, voice: draft["voice"]?.string ?? "eve") { text("voice").wrappedValue = $0 }
                .disabled(!mayChange)
        }
    }

    private var talking: some View {
        Group {
            Named(pages.form_talk)
            Segmented(
                name: pages.form_talk,
                options: [
                    (value: "short", text: pages.form_talkNames_short),
                    (value: "explained", text: pages.form_talkNames_explained),
                    (value: "warm", text: pages.form_talkNames_warm),
                ], chosen: chosenTalk
            ) {
                talk = $0
                saved = false
            }
        }
    }

    private func text(_ name: String) -> Binding<String> {
        Binding(
            get: { draft[name]?.string ?? "" },
            set: {
                draft = draft.setting(name, .text($0))
                saved = false
            })
    }

    /// What is on the ⋯ of the page. The one the person talks to first is never hidden nor retired.
    private var care: [Choice] {
        var choices = [
            Choice(name: pages.sharing_duplicate) { copying = true },
            Choice(name: pages.sharing_download) { copying = true },
        ]
        if team.count > 1 { choices.append(Choice(name: pages.sharing_team) { sendingTeam = true }) }
        if bot.retired {
            return choices + [Choice(name: pages.teamCare_bringBack) { send(.unretire(id)) }]
        }
        let paused = bot.pausedUntil != nil
        choices.append(
            Choice(name: paused ? pages.teamCare_resume : pages.teamCare_pauseTomorrow) {
                send(.pause([id], until: paused ? nil : tomorrowMorning()))
            })
        if !assistant {
            let hidden = graph.team.arranged.hidden.contains(id)
            choices.append(
                Choice(name: hidden ? pages.teamCare_showInList : pages.teamCare_hide) {
                    graph.tell { $0.write(.hide([id], hidden: !hidden)) }
                })
            choices.append(Choice(name: pages.teamCare_retireMenu) { retiring = true })
        }
        return choices
    }

    private func send(_ command: Command, then: @escaping @MainActor () -> Void = {}) {
        guard let session = graph.session else { return }
        failed = ""
        Task {
            if let reason = await session.refusal(command) {
                failed = words.refused(reason)
            } else {
                then()
            }
        }
    }

    private func ask() {
        let id = id
        let assistant = assistant
        graph.tell { session in
            session.read(Questions.profile(id))
            if assistant { session.read(Questions.persona) }
        }
    }

    private func save() {
        guard let session = graph.session else { return }
        let name = (draft["name"]?.string ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        let sent = draft.setting("name", .text(name))
        let manner = talks.first { $0.key == chosenTalk }
        var spoken: Value?
        if talked, let persona, let manner {
            spoken = persona.setting("manner", .text(manner.manner)).setting("length", .text(manner.length))
        }
        sending = true
        failed = ""
        Task {
            var reason = await session.refusal(.updateAgent(id, sent))
            if reason == nil {
                draft = sent
                kept = sent
                if let spoken { reason = await session.refusal(.setPersona(spoken)) }
            }
            sending = false
            if let reason {
                failed = words.refused(reason)
            } else {
                saved = true
                talk = nil
                ask()
            }
        }
    }

    private func remove() {
        send(.removeAgent(id)) { dismiss() }
    }

    private func retire(_ heir: String?) {
        send(.retire(id, heir: heir)) { dismiss() }
    }
}

/// Retiring a bot, with somebody to see to its routines.
private struct RetireSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let bot: Agent
    let retire: (String?) -> Void
    /// Nothing chosen yet: the first that could, as the web; empty: nobody.
    @State var chosen: String?

    var body: some View {
        let told = graph.team.answer(Questions.retiring(bot.id))
        let heir = chosen ?? told?.heirs.first?.agentId ?? ""
        SheetBox(title: pages.teamCare_retireTitle(bot.name)) {
            if let told {
                Note(pages.teamCare_keepsTalk(told.routines))
                ForEach(told.heirs, id: \.agentId) { one in
                    let other = graph.team.agent(one.agentId)
                    OptionRow(text: other.name, on: heir == other.id, choose: { chosen = other.id }) {
                        BotFace(shape: other.shape, tone: tone(other.color), size: 32)
                    }
                }
                OptionRow(
                    text: pages.teamCare_nobody, on: heir.isEmpty, detail: pages.teamCare_nobodyDetail
                ) { chosen = "" }
                Submit(text: pages.teamCare_retire) {
                    dismiss()
                    retire(heir.isEmpty ? nil : heir)
                }
                PillButton(text: words.cancel, fill: .quiet, wide: true) { dismiss() }
            } else {
                ProgressView().frame(maxWidth: .infinity, minHeight: 96)
            }
        }
        .task { graph.tell { $0.read(Questions.retiring(bot.id)) } }
    }
}
