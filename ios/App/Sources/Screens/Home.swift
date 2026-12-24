// The first screen: the bots, what waits for the person, what got ready and the box to ask.
import AnarchyShared
import SwiftUI

/// The greeting of a phone, which web/src/home/HomePage.svelte writes apart from the sizes.
private let greeting = LetterSize(24, 30)

struct Home: View {
    @Environment(\.words) var words
    @Environment(\.locale) var locale
    let graph: Graph
    let way: Way
    @State var draft = ""

    var body: some View {
        let team = graph.team
        let bots = team.bots
        let requests = team.workspace?.requests ?? []
        VStack(spacing: 0) {
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 14) {
                    header(team, bots: bots, requests: requests.count)
                    Offline(graph: graph)
                    if team.workspace != nil && bots.isEmpty { noBots(team) }
                    if bots.count > 1 { row(of: Array(bots.dropFirst()), team) }
                    RequestCards(graph: graph, way: way)
                    lists(team)
                    let quiet = requests.isEmpty && team.home?.ready.isEmpty != false
                    if !bots.isEmpty && quiet && !team.watches { suggestions }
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
    }

    private func header(_ team: TeamState, bots: [Agent], requests: Int) -> some View {
        let time = now()
        let working = bots.filter { [.working, .thinking].contains(team.stateOf($0.id, now: time)) }.count
        return HStack(spacing: 14) {
            if let main = bots.first {
                BotFace(shape: main.shape, tone: tone(main.color), size: 60, state: team.stateOf(main.id, now: time))
            }
            VStack(alignment: .leading, spacing: 0) {
                Title(
                    words.homePage_greeting(Calendar.current.component(.hour, from: Date()), team.myName),
                    size: greeting)
                // On a phone the requests are on screen right below, so only they are said.
                let summary = Text(words.homePage_summary(requests == 0 ? working : 0, requests))
                    .letters()
                    .foregroundStyle(Tint.muted)
                if requests == 0 {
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

    @ViewBuilder
    private func lists(_ team: TeamState) -> some View {
        let ready = team.home?.ready ?? []
        if !ready.isEmpty {
            said(words.homePage_ready)
            ForEach(Array(ready.enumerated()), id: \.offset) { _, one in
                Button {
                    way.go(.chat(one.conversationId, []))
                } label: {
                    Passed(agent: team.agent(one.agentId), title: one.title, at: words.when(one.at, locale: locale))
                }
                .buttonStyle(.plain)
            }
        }
        let coming = team.home?.coming ?? []
        if !coming.isEmpty {
            said(words.homePage_coming)
            ForEach(Array(coming.enumerated()), id: \.offset) { _, one in
                Passed(agent: team.agent(one.agentId), title: one.name, at: words.when(one.at, locale: locale))
            }
        }
    }

    private func said(_ text: String) -> some View {
        Text(text).letters(Letters.s13, .medium).foregroundStyle(Tint.muted)
    }

    private var suggestions: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                ForEach(words.homePage_suggestions, id: \.self) { one in
                    PillButton(text: one, height: 40) { draft = one }
                }
            }
        }
    }
}

/// A line of something that got ready or is coming.
private struct Passed: View {
    let agent: Agent
    let title: String
    let at: String

    var body: some View {
        HStack(spacing: 10) {
            BotFace(shape: agent.shape, tone: tone(agent.color), size: 32)
            Text(title).letters().lineLimit(2).frame(maxWidth: .infinity, alignment: .leading)
            Text(at).letters(Letters.s13).foregroundStyle(Tint.muted)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .frame(minHeight: 56)
        .boxed(radius: 100)
        .contentShape(Capsule())
    }
}
