// The first screen, in the order of the web on a phone (web/src/home): the bots, what waits for the
// person, what is going on, what got ready, what comes and the box to ask.
import AnarchyShared
import SwiftUI

/// The greeting of a phone, which web/src/home/HomePage.svelte writes apart from the sizes.
private let greeting = LetterSize(24, 30)

/// The height of the scene behind the screen, and how far down the screen starts over it.
private let sceneHeight = 136.0
private let sheetFrom = 112.0

/// Beside each suggestion, in the order of the words.
private let suggested = [Icons.plane, Icons.mail, Icons.receipt]

struct Home: View {
    @Environment(\.words) var words
    @Environment(\.locale) var locale
    @Environment(\.colorScheme) var scheme
    let graph: Graph
    let way: Way
    @State var draft = ""

    var body: some View {
        let team = graph.team
        let time = now()
        let bots = team.bots
        let requests = team.workspace?.requests ?? []
        let waits = { (bot: Agent) in team.stateOf(bot.id, now: time) == .waiting }
        let busy = bots.filter { [.waiting, .working, .thinking].contains(team.stateOf($0.id, now: time)) }
        let main = bots.first
        // Any answer still on its way counts, taken or not.
        let answered = team.writes.contains { $0.command.type == "keepRoutines" }
        let away = main == nil || team.watches || answered ? nil : team.home?.away
        // The main bot waits too while its question about the routines has no answer.
        let asksAway = away != nil && main.map { !waits($0) } == true
        let waiting = busy.filter(waits).count + (asksAway ? 1 : 0)
        let working = busy.filter { !waits($0) && !(asksAway && $0.id == main?.id) }.count
        let going = (team.workspace?.runs ?? []).filter { $0.state == "running" }
        let today = Days.text(Date())
        let due = team.things([Questions.today(today)]).dueToday(today)
        let quiet = busy.isEmpty && requests.isEmpty && going.isEmpty && away == nil
        VStack(spacing: 0) {
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 14) {
                    header(team, main: main, waiting: waiting, busy: working)
                    Offline(graph: graph)
                    if team.workspace != nil && bots.isEmpty { noBots(team) }
                    // Whoever waits comes first.
                    let others = Array(bots.dropFirst())
                    if !others.isEmpty { row(of: others.filter(waits) + others.filter { !waits($0) }, team) }
                    if quiet && !bots.isEmpty && !team.watches { suggestions }
                    if let main, let away {
                        AwayCard(graph: graph, main: main, away: away, first: requests.isEmpty)
                    }
                    RequestCards(graph: graph, way: way)
                    ForEach(going) { RunCard(way: way, run: $0) }
                    ForEach(busy) { work($0, team) }
                    if !due.isEmpty { DueToday(due: due) }
                    ready(team)
                    coming(team)
                    if quiet && !bots.isEmpty { canDo(bots) }
                }
                .padding(.horizontal, 16)
                .padding(.bottom, 8)
            }
            .scrollDismissesKeyboard(.interactively)
            if let main = bots.first, !team.watches {
                AskBox(text: $draft) {
                    let text = draft.trimmingCharacters(in: .whitespacesAndNewlines)
                    draft = ""
                    let id = newId()
                    graph.tell { $0.create([main.id], text, conversationId: id) }
                    way.go(.chat(id, [main.id]))
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 4)
            }
            Tabs(way: way, waiting: requests.count)
        }
        // Anything that happens may have changed what is ready and what comes.
        .task(id: team.workspace) {
            graph.tell {
                $0.askHome()
                $0.read(Questions.today(Days.text(Date())))
            }
        }
        .modifier(OverScene(graph: graph, backdrop: Backdrop(team.background, dark: scheme == .dark)))
    }

    private func header(_ team: TeamState, main: Agent?, waiting: Int, busy: Int) -> some View {
        HStack(spacing: 14) {
            if let main {
                BotFace(shape: main.shape, tone: tone(main.color), size: 60, state: team.stateOf(main.id, now: now()))
            }
            VStack(alignment: .leading, spacing: 0) {
                Title(
                    words.homePage_greeting(Calendar.current.component(.hour, from: Date()), team.myName),
                    size: greeting)
                // On a phone the requests are on screen right below, so only they are said.
                let summary = Text(words.homePage_summary(waiting > 0 ? 0 : busy, waiting))
                    .letters()
                    .foregroundStyle(Tint.muted)
                if team.workspace?.requests.isEmpty != false {
                    summary
                } else {
                    Button {
                        way.go(.requests)
                    } label: {
                        summary
                    }.buttonStyle(.plain)
                }
            }
        }
        .padding(.top, 12)
    }

    private func noBots(_ team: TeamState) -> some View {
        Card {
            Text(words.app_noBots).letters()
            if !team.watches {
                PillButton(text: words.createBot, fill: .strong, wide: true) { way.go(.newBot) }
                    .accessibilityIdentifier("newBot")
            }
        }
    }

    private func row(of others: [Agent], _ team: TeamState) -> some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(alignment: .top, spacing: 8) {
                ForEach(others) { bot in
                    Button {
                        way.go(.chat(nil, [bot.id]))
                    } label: {
                        VStack(spacing: 0) {
                            BotFace(
                                shape: bot.shape, tone: tone(bot.color), size: 52,
                                state: team.stateOf(bot.id, now: now()))
                            Text(bot.name).letters(Letters.s13).lineLimit(1)
                        }
                        .frame(width: 68)
                        .padding(.vertical, 4)
                        .contentShape(RoundedRectangle(cornerRadius: 14))
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }

    private var suggestions: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                ForEach(Array(words.homePage_suggestions.enumerated()), id: \.offset) { at, one in
                    Button {
                        draft = one
                    } label: {
                        HStack(spacing: 8) {
                            Icon(
                                art: suggested.indices.contains(at) ? suggested[at] : Icons.sparkle, ink: Tint.muted,
                                size: 16)
                            Text(one).letters(Letters.s15, .medium)
                        }
                        .padding(.horizontal, 16)
                        .frame(minHeight: 44)
                        .boxed(radius: 100)
                        .contentShape(Capsule())
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }

    /// A bot that works, or waits for the person.
    private func work(_ bot: Agent, _ team: TeamState) -> some View {
        let doing = team.stateOf(bot.id, now: now())
        let conversationId = team.busyIn(bot.id)
        let title = team.workspace?.conversations.first { $0.id == conversationId }?.title
        let step = doing == .waiting ? nil : team.atIt(words, bot.id)
        let run = team.workspace?.runs.first {
            $0.conversationId == conversationId && $0.steps.indices.contains($0.step)
                && $0.steps[$0.step].agentId == bot.id
        }
        return Button {
            if let conversationId { way.go(.chat(conversationId, [])) }
        } label: {
            Card(radius: 24) {
                HStack(spacing: 12) {
                    BotFace(shape: bot.shape, tone: tone(bot.color), size: 48, state: doing)
                    VStack(alignment: .leading, spacing: 0) {
                        Text(title ?? bot.name).letters(Letters.s15, .semibold).lineLimit(1)
                        Text(step ?? words.botState[doing.rawValue] ?? "")
                            .letters(Letters.s13)
                            .foregroundStyle(stateInk(doing))
                            .lineLimit(1)
                            .accessibilityLabel("\(bot.name). \(step ?? words.botState[doing.rawValue] ?? "")")
                    }
                }
                // Only a flow says how much is left.
                if let run { Segments(lit: run.lit, tone: doing == .waiting ? Tint.orange : Tint.green) }
            }
        }
        .buttonStyle(.plain)
    }

    @ViewBuilder
    private func ready(_ team: TeamState) -> some View {
        let ready = team.home?.ready ?? []
        if !ready.isEmpty {
            list(words.homePage_ready) {
                ForEach(Array(ready.enumerated()), id: \.offset) { _, one in
                    let agent = team.agent(one.agentId)
                    Button {
                        way.go(.chat(one.conversationId, []))
                    } label: {
                        Passed(title: one.title, under: "\(agent.name), \(words.when(one.at, locale: locale))") {
                            if one.files {
                                Icon(art: Icons.fileText, ink: Tint.yellow, size: 40, lit: true)
                            } else {
                                BotFace(shape: agent.shape, tone: tone(agent.color), size: 40)
                            }
                        }
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }

    @ViewBuilder
    private func coming(_ team: TeamState) -> some View {
        let coming = team.home?.coming ?? []
        if !coming.isEmpty {
            list(words.homePage_coming) {
                ForEach(Array(coming.enumerated()), id: \.offset) { _, one in
                    let agent = team.agent(one.agentId)
                    Passed(title: one.name, beside: words.comingIn(one.at, locale: locale)) {
                        BotFace(shape: agent.shape, tone: tone(agent.color), size: 32)
                    }
                    .accessibilityElement(children: .combine)
                }
            }
        }
    }

    /// What each bot is for, while there is nothing else to show.
    private func canDo(_ bots: [Agent]) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Title(words.homePage_canDo, size: Letters.s16)
            ForEach(bots) { bot in
                Button {
                    way.go(.chat(nil, [bot.id]))
                } label: {
                    Passed(title: bot.name, under: bot.role) {
                        BotFace(shape: bot.shape, tone: tone(bot.color), size: 40)
                    }
                }
                .buttonStyle(.plain)
            }
        }
    }

    private func list(_ title: String, @ViewBuilder rows: () -> some View) -> some View {
        let lines = rows()
        return Card(radius: 24, spacing: 4) {
            Title(title, size: Letters.s16)
            lines
        }
    }
}

/// With the scene behind the whole first screen, the screen stands over it as a sheet.
private struct OverScene: ViewModifier {
    let graph: Graph
    let backdrop: Backdrop?
    @State private var photo: UIImage?

    func body(content: Content) -> some View {
        if let backdrop, backdrop.way == "home" {
            GeometryReader { screen in
                let above = screen.safeAreaInsets.top
                let corners = UnevenRoundedRectangle(topLeadingRadius: 24, topTrailingRadius: 24)
                ZStack(alignment: .top) {
                    SceneView(
                        backdrop: backdrop, frame: backdrop.frame("head", width: screen.size.width),
                        width: screen.size.width, height: sceneHeight, team: graph.team, photo: photo
                    )
                    .offset(y: -above)
                    content
                        .background(Tint.window, in: corners)
                        .clipShape(corners)
                        .padding(.top, max(8, sheetFrom - above))
                }
            }
            .barInk(backdrop.skyBar)
            .task(id: backdrop.photo?.taken) { photo = await graph.backgroundPhoto(backdrop.photo?.taken) }
        } else {
            content
        }
    }
}

/// A line of something that got ready, is coming or a bot can do.
private struct Passed<Lead: View>: View {
    let title: String
    var under = ""
    var beside = ""
    @ViewBuilder let lead: Lead

    var body: some View {
        HStack(spacing: 12) {
            lead
            VStack(alignment: .leading, spacing: 0) {
                Text(title).letters(Letters.s15, beside.isEmpty ? .semibold : .medium).lineLimit(2)
                if !under.isEmpty { Text(under).letters(Letters.s13).foregroundStyle(Tint.muted).lineLimit(1) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if !beside.isEmpty { Text(beside).letters(Letters.s13).foregroundStyle(Tint.muted) }
        }
        .frame(minHeight: 56)
        .contentShape(Rectangle())
    }
}
