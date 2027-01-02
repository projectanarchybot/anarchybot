// Looking for words in the conversations, a bot by its name after an @, and what is left to read or pinned
// (web/src/search).
import AnarchyShared
import SwiftUI

/// Long enough not to ask at every letter of a word being typed.
private let pause = Duration.milliseconds(80)

private struct Sought: Hashable {
    let text: String
    let show: String
    let here: Bool
}

struct Search: View {
    @Environment(\.words) private var words
    @Environment(\.locale) private var locale
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let way: Way
    @State private var text = ""
    @State private var show = "all"
    @State private var here = false
    /// Nothing until the server answers what is typed now.
    @State private var found: [SearchFound]?
    @FocusState private var typing: Bool

    /// An @ calls a bot by name instead of looking for words.
    private var calling: Bool { text.hasPrefix("@") }

    var body: some View {
        let team = graph.team
        let typed = String(text.dropFirst(calling ? 1 : 0)).trimmingCharacters(in: .whitespaces)
        let called = calling ? SearchHit.bots(team, words, named: typed) : []
        let lines = show == "all" ? called : called + SearchHit.kept(team, unread: show == "unread", typed: typed)
        let status = status(lines.count)
        VStack(spacing: 0) {
            HStack(spacing: 4) {
                IconButton(art: Icons.chevronLeft, label: words.back, size: 44, drawn: 22) { dismiss() }
                PillField(hint: words.search_field, text: $text, leading: Icons.search, ring: Tint.line)
                    .focused($typing)
                    // Of the field with its drawing: without this, each of the two would have the name.
                    .accessibilityElement(children: .contain)
                    .accessibilityIdentifier("searchField")
            }
            .padding(.leading, 8)
            .padding(.trailing, 16)
            .padding(.top, 6)
            Listing(graph: graph, spacing: 8) {
                let unread = SearchHit.kept(team, unread: true, typed: "").count
                Segmented(
                    name: words.contacts_show,
                    options: [
                        (value: "all", text: words.contacts_all),
                        (value: "unread", text: words.contacts_unread(unread)),
                        (value: "pinned", text: words.contacts_pinned),
                    ], chosen: show
                ) { show = $0 }
                .padding(.top, 8)
                if show == "all" && !calling {
                    Segmented(
                        name: words.search_where,
                        options: [
                            (value: "everywhere", text: words.search_everywhere),
                            (value: "here", text: words.search_here),
                        ], chosen: here ? "here" : "everywhere"
                    ) { here = $0 == "here" }
                }
                if !status.isEmpty {
                    Text(status).letters().foregroundStyle(Tint.muted).padding(.horizontal, 6)
                }
                ForEach(lines) { line(team, $0) }
                ForEach(found ?? []) { result(team, $0) }
            }
        }
        .onAppear { typing = true }
        .onChange(of: status) { _, said in
            if !said.isEmpty { AccessibilityNotification.Announcement(said).post() }
        }
        .task(id: Sought(text: text, show: show, here: here)) { await search() }
    }

    private func status(_ lines: Int) -> String {
        if lines == 0 {
            if calling { return words.contacts_noBot }
            if show == "unread" { return words.contacts_noUnread }
            if show == "pinned" { return words.contacts_noPinned }
            return found.map { words.search_results($0.count) } ?? ""
        }
        return words.contacts_found(lines + (found?.count ?? 0))
    }

    private func search() async {
        found = nil
        let asked = text.trimmingCharacters(in: .whitespaces)
        guard !asked.isEmpty, !calling, show == "all",
            (try? await Task.sleep(for: pause)) != nil, let session = graph.session
        else { return }
        let answer = await session.search(asked, projectId: here ? graph.team.workspace?.project?.id : nil)
        if !Task.isCancelled { found = answer }
    }

    private func line(_ team: TeamState, _ hit: SearchHit) -> some View {
        Button {
            if let conversation = hit.conversationId {
                way.go(.chat(conversation, hit.agentId.map { [$0] } ?? []))
            } else if let bot = hit.agentId {
                way.go(.chat(nil, [bot]))
            }
        } label: {
            HStack(spacing: 12) {
                face(team, hit.agentId)
                VStack(alignment: .leading, spacing: 2) {
                    Text(hit.title).letters(Letters.s15, .semibold).lineLimit(1)
                    Text(hit.note).letters(Letters.s13).foregroundStyle(Tint.muted).lineLimit(1)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if hit.unread {
                    Circle().fill(Tint.orange).frame(width: 10, height: 10).accessibilityLabel(words.unread)
                }
            }
            .fieldRow()
        }
        .buttonStyle(.plain)
    }

    private func result(_ team: TeamState, _ one: SearchFound) -> some View {
        let at = words.when(one.at, locale: locale)
        var piece = AttributedString(one.before)
        var match = AttributedString(one.match)
        match.foregroundColor = Tint.ink
        match.inlinePresentationIntent = .stronglyEmphasized
        piece += match
        piece += AttributedString(one.after)
        return Button {
            if !one.projectId.isEmpty && one.projectId != team.workspace?.project?.id {
                let session = graph.session
                Task { _ = await session?.refusal(.project(one.projectId)) }
            }
            way.go(.found(one.conversationId, one.messageId))
        } label: {
            HStack(alignment: .top, spacing: 14) {
                face(team, one.agentId)
                VStack(alignment: .leading, spacing: 2) {
                    HStack(alignment: .firstTextBaseline, spacing: 12) {
                        Text(one.title).letters(Letters.s15, .semibold).lineLimit(1)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        Text(at.prefix(1).uppercased() + at.dropFirst()).letters(Letters.s13)
                            .foregroundStyle(Tint.muted)
                    }
                    Text(piece).letters(Letters.s15).foregroundStyle(Tint.muted).lineLimit(2)
                }
            }
            .padding(.vertical, 12)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    /// The bot who wrote, or the person.
    @ViewBuilder
    private func face(_ team: TeamState, _ agentId: String?) -> some View {
        if let agentId {
            let bot = team.agent(agentId)
            BotFace(shape: bot.shape, tone: tone(bot.color), size: 36, state: team.stateOf(agentId, now: now()))
        } else {
            Icon(art: Icons.user, ink: Tint.muted, size: 36)
        }
    }
}
