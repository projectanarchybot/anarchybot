// The bots, the groups and the other subjects, as the list of conversations of a phone.
import AnarchyShared
import SwiftUI

/// A bot opens its latest subject alone; what that does not open is under "Outros assuntos".
private struct Contacts {
    var bots: [Agent]
    var latest: [String: ConversationSummary] = [:]
    var groups: [ConversationSummary]
    var older: [ConversationSummary]

    init(_ team: TeamState, search: String) {
        let all = team.workspace?.conversations ?? []
        let everyone = team.bots
        for bot in everyone {
            latest[bot.id] = all.first { $0.agentIds == [bot.id] }
        }
        let opened = Set(latest.values.map(\.id))
        let found = { (text: String) in search.isEmpty || text.localizedStandardContains(search) }
        bots = everyone.filter { found($0.name) }
        groups = all.filter { $0.agentIds.count > 1 && found($0.title) }
        older = all.filter { $0.agentIds.count <= 1 && !opened.contains($0.id) && found($0.title) }
    }
}

struct Chats: View {
    @Environment(\.words) var words
    let graph: Graph
    let way: Way
    @State var search = ""

    var body: some View {
        let team = graph.team
        let contacts = Contacts(team, search: search)
        VStack(spacing: 0) {
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 4) {
                    Title(words.conversations).padding(EdgeInsets(top: 8, leading: 4, bottom: 6, trailing: 0))
                    PillField(hint: words.openSearch, text: $search, leading: Icons.search, ring: Tint.line)
                    Offline(graph: graph, retry: false)
                    heading(words.yourBots) {
                        if !team.watches {
                            IconButton(art: Icons.plus, label: words.createBot, drawn: 16) { way.go(.newBot) }
                        }
                    }
                    if team.workspace != nil && team.bots.isEmpty {
                        Text(words.app_noBots).letters().foregroundStyle(Tint.muted).padding(8)
                    }
                    ForEach(contacts.bots) { bot in
                        BotContact(team: team, bot: bot, conversation: contacts.latest[bot.id]) {
                            way.go(.chat(contacts.latest[bot.id]?.id, [bot.id]))
                        }
                    }
                    if !contacts.groups.isEmpty {
                        heading(words.groupsTitle) { EmptyView() }
                        ForEach(contacts.groups) { group in
                            GroupContact(team: team, group: group) { way.go(.chat(group.id, group.agentIds)) }
                        }
                    }
                    if !contacts.older.isEmpty {
                        heading(words.olderSubjects) { EmptyView() }
                        ForEach(contacts.older) { one in
                            Button {
                                way.go(.chat(one.id, one.agentIds))
                            } label: {
                                Text(one.title)
                                    .letters()
                                    .foregroundStyle(Tint.muted)
                                    .lineLimit(2)
                                    .padding(.horizontal, 10)
                                    .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
                                    .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
                .padding(.horizontal, 12)
            }
            .scrollDismissesKeyboard(.interactively)
            Tabs(way: way, waiting: team.workspace?.requests.count ?? 0)
        }
    }

    private func heading(_ title: String, @ViewBuilder action: () -> some View) -> some View {
        HStack {
            Text(title)
                .letters(Letters.s13, .medium)
                .foregroundStyle(Tint.muted)
                .frame(maxWidth: .infinity, alignment: .leading)
                .accessibilityAddTraits(.isHeader)
            action()
        }
        .padding(.leading, 10)
        .frame(minHeight: 48)
    }
}

private struct ContactRow<Lead: View>: View {
    let name: String
    let line: String
    var tint = Tint.muted
    var waiting = 0
    var at = ""
    /// Whether an answer of the bot is on its way, shown in place of the time.
    var answering = false
    let action: () -> Void
    @ViewBuilder let lead: Lead

    var body: some View {
        Button(action: action) {
            HStack(spacing: 12) {
                lead
                VStack(alignment: .leading, spacing: 0) {
                    Text(name).letters(Letters.s15, .semibold).lineLimit(1)
                    Text(line).letters(Letters.s13).foregroundStyle(tint).lineLimit(1)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                VStack(alignment: .trailing, spacing: 4) {
                    if answering {
                        Dots(size: 4).foregroundStyle(Tint.greenInk)
                    } else if !at.isEmpty {
                        Text(at).letters(Letters.s12).foregroundStyle(Tint.muted)
                    }
                    if waiting > 0 { Count(number: waiting) }
                }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 6)
            .frame(minHeight: 62)
            .contentShape(RoundedRectangle(cornerRadius: 18))
        }
        .buttonStyle(.plain)
    }
}

private struct BotContact: View {
    @Environment(\.words) private var words
    @Environment(\.locale) private var locale
    let team: TeamState
    let bot: Agent
    let conversation: ConversationSummary?
    let open: () -> Void

    var body: some View {
        let doing = team.stateOf(bot.id, now: now())
        let waiting = team.workspace?.requests.filter { $0.agentId == bot.id } ?? []
        let step = team.workspace?.live.map(\.activity).first { $0.agentId == bot.id && $0.state == "working" }?.step
        let request = waiting.first
        let idle = doing == .listening && bot.id == team.assistantId ? words.askMe : conversation?.title
        let fallback = bot.role.isEmpty ? words.botState[doing.rawValue] ?? "" : bot.role
        let line = request.map { words.request($0.approval.kind) } ?? step.map { words.doing($0) } ?? idle ?? fallback
        ContactRow(
            name: bot.name, line: line,
            tint: request != nil ? Tint.orangeInk : step != nil ? Tint.greenInk : Tint.muted,
            waiting: waiting.count, at: words.when(request?.at ?? bot.freeSince ?? 0, locale: locale),
            answering: doing == .working || doing == .thinking, action: open
        ) {
            BotFace(shape: bot.shape, tone: tone(bot.color), size: 44, state: doing)
        }
    }
}

private struct GroupContact: View {
    @Environment(\.words) private var words
    let team: TeamState
    let group: ConversationSummary
    let open: () -> Void

    var body: some View {
        let asking = team.workspace?.requests.first { $0.conversationId == group.id }
        let agents = group.agentIds.map { team.agent($0) }
        ContactRow(
            name: group.title,
            line: asking.map { "\(team.agent($0.agentId).name) \(words.waitingForYou)" }
                ?? agents.map(\.name).joined(separator: ", "),
            tint: asking != nil ? Tint.orangeInk : Tint.muted, waiting: group.waiting, action: open
        ) {
            ZStack {
                ForEach(Array(agents.prefix(2).enumerated()), id: \.offset) { at, agent in
                    BotFace(shape: agent.shape, tone: tone(agent.color), size: 30)
                        .frame(width: 44, height: 44, alignment: at == 0 ? .topLeading : .bottomTrailing)
                }
            }
        }
    }
}
