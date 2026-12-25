// One conversation: what was said, what is being done now and the box to say more. A conversation not yet
// begun is its bots and the box.
import AnarchyShared
import SwiftUI

private let end = "end"

/// What makes the end of a conversation another height all at once: a request in place of a step, a pill that goes.
private struct Ending: Equatable {
    let message: String?
    let open: Bool
    let approval: String?
    let answer: String?
    let states: [String]
}

struct Chat: View {
    @Environment(\.words) var words
    let graph: Graph
    /// Nothing until the first message of a new conversation.
    @State var id: String?
    let agentIds: [String]
    @State var draft = ""
    /// Whether what is written while a bot works waits its turn instead of being said at once.
    @State var after = false
    @State var listing = false
    /// The first message before older ones were asked for, to stay where one was reading.
    @State var oldest: String?
    /// Whether the reading is at the end, which is then followed.
    @State var atEnd = true

    private var conversation: Conversation? { id.flatMap { graph.team.conversations[$0] } }

    var body: some View {
        let team = graph.team
        let agents = (conversation?.agentIds ?? agentIds).map { team.agent($0) }
        let names = agents.map(\.name).joined(separator: ", ")
        let activities = conversation?.activities ?? []
        let working = activities.first { $0.state == "working" }
        let attachments = conversation?.attachments ?? []
        VStack(spacing: 0) {
            Header(title: title(names), under: names) {
                if !attachments.isEmpty {
                    let label = "\(words.conversationMenu_attachments), \(attachments.count)"
                    IconButton(art: Icons.paperclip, label: label) { listing.toggle() }
                }
                if let working, let id {
                    PillButton(text: words.stopHere, height: 40) {
                        graph.tell { $0.stopAnswer(id, agentId: working.agentId) }
                    }
                    .accessibilityIdentifier("stop")
                }
            }
            Offline(graph: graph).padding(.horizontal, 16)
            if listing {
                Card {
                    ForEach(attachments) { Text($0.name).letters().lineLimit(2) }
                }
                .padding(.horizontal, 16)
            }
            messages(team, activities: activities)
            foot(team, activities: activities, working: working)
        }
        // What the server does not give without being asked, and who is looking.
        .task(id: id) {
            guard let id else { return }
            graph.tell {
                $0.open(id)
                $0.watching(id)
            }
            Notices.cancel(id)
        }
        .onDisappear { graph.tell { $0.watching(nil) } }
        // A refused message gives its text back to be changed.
        .onChange(of: id.flatMap { team.refused[$0] }, initial: true) { _, refused in
            if let refused, draft.isEmpty { draft = refused.text }
        }
    }

    private func title(_ names: String) -> String {
        if let title = conversation?.title, !title.isEmpty { return title }
        return names.isEmpty ? words.newConversation : names
    }

    private func messages(_ team: TeamState, activities: [Activity]) -> some View {
        let shown = id.map { team.messages(of: $0) } ?? []
        let own = shown.last { $0.agentId == nil }?.id
        let last = shown.last
        let ending = Ending(
            message: last?.id, open: last?.open == true, approval: last?.approval?.id, answer: last?.approval?.answer,
            states: activities.map(\.state))
        return ScrollViewReader { scroll in
            ScrollView {
                LazyVStack(spacing: 16) {
                    ForEach(shown) { message in
                        MessageRow(
                            graph: graph, message: message, agent: message.agentId.map { team.agent($0) },
                            queued: team.queued.contains(message.id), face: face(of: message),
                            reader: message.readBy.map { team.agent($0).name },
                            asker: message.asked.map { team.agent($0.agentId).name },
                            writer: message.agentId == nil ? team.otherPerson(message.by) : nil
                        )
                        .id(message.id)
                        .onAppear { older(before: message.id, in: shown) }
                    }
                    Color.clear.frame(height: 1).id(end)
                        .onAppear { atEnd = true }
                        .onDisappear { atEnd = false }
                }
                .padding(.horizontal, 16)
                .padding(.top, 16)
            }
            .defaultScrollAnchor(.bottom)
            .scrollDismissesKeyboard(.interactively)
            .accessibilityIdentifier("messages")
            // One's own message is followed to the end, wherever the reading was.
            .onChange(of: own) { scroll.scrollTo(end, anchor: .bottom) }
            // The list guesses the height of what it has not drawn yet, and stays past the end when that gets shorter:
            // a request was left out of sight. It is brought back once the new height is known.
            .onChange(of: ending) {
                guard atEnd else { return }
                Task { scroll.scrollTo(end, anchor: .bottom) }
            }
            .onChange(of: shown.first?.id) {
                if let oldest { scroll.scrollTo(oldest, anchor: .top) }
                oldest = nil
            }
        }
    }

    private func older(before messageId: String, in shown: [Message]) {
        guard let id, conversation?.hasOlder == true, messageId == shown.first?.id, oldest != messageId else { return }
        oldest = messageId
        graph.tell { $0.loadOlder(id) }
    }

    /// The face of a row says what the bot does, only on the answer that is being made or has just ended.
    private func face(of message: Message) -> BotState? {
        if message.approval != nil && message.approval?.answer == nil { return .waiting }
        if message.open {
            return !message.text.isEmpty || message.steps.contains { $0.status == "running" } ? .working : .thinking
        }
        let done = conversation?.activities.contains { $0.agentId == message.agentId && $0.state == "done" } == true
        return done && conversation?.messages.last { $0.agentId == message.agentId }?.id == message.id ? .done : nil
    }

    private func foot(_ team: TeamState, activities: [Activity], working: Activity?) -> some View {
        let last = conversation?.messages.last
        let suggested = working == nil && last?.agentId != nil && last?.open == false ? last?.next : nil
        return VStack(alignment: .leading, spacing: 8) {
            ForEach(team.sending.filter { $0.conversationId == id }, id: \.self) { file in
                sending(file)
            }
            if let refused = id.flatMap({ team.refused[$0] }) {
                Failure(text: words.unsent_said(words.refusal[refused.reason] ?? refused.reason))
            }
            ForEach(activities, id: \.agentId) { activity in
                Pill(agent: team.agent(activity.agentId), activity: activity) {
                    guard let id else { return }
                    graph.tell { $0.stopOrResume(id, activity) }
                }
            }
            if working != nil {
                HStack(spacing: 8) {
                    PillButton(text: words.sayNow, fill: after ? .outline : .strong, height: 40) { after = false }
                    PillButton(text: words.sayAfter, fill: after ? .strong : .outline, height: 40) { after = true }
                }
            }
            if let suggested, draft.isEmpty {
                Suggestion(text: suggested) { draft = suggested }
            }
            AskBox(text: $draft, conversationId: id, graph: graph) { send(working: working) }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 4)
    }

    private func sending(_ file: Sending) -> some View {
        HStack(spacing: 8) {
            Text(file.name)
                .letters(Letters.s13)
                .foregroundStyle(Tint.muted)
                .lineLimit(1)
                .frame(maxWidth: .infinity, alignment: .leading)
            if file.failed != nil {
                Text(words.unsent_said("")).letters(Letters.s13).foregroundStyle(Tint.redInk)
                IconButton(art: Icons.x, label: words.close, size: 32, drawn: 14) { graph.tell { $0.forget(file) } }
            }
        }
    }

    private func send(working: Activity?) {
        let text = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        if text.isEmpty { return }
        draft = ""
        if let id {
            let steer = after ? nil : working?.agentId
            graph.tell { $0.send(id, text, steer: steer) }
        } else {
            let made = newId()
            let agentIds = agentIds
            graph.tell { $0.create(agentIds, text, conversationId: made) }
            id = made
        }
    }
}

/// The next thing to ask that the answer suggests. A press writes it, and sends nothing.
private struct Suggestion: View {
    let text: String
    let use: () -> Void

    var body: some View {
        Button(action: use) {
            HStack(spacing: 8) {
                Icon(art: Icons.sparkle, ink: Tint.muted, size: 16)
                Text(text).letters(Letters.s15, .medium).lineLimit(1)
            }
            .padding(.horizontal, 16)
            .frame(minHeight: 44)
            .overlay(RoundedRectangle(cornerRadius: 22).strokeBorder(Tint.line))
            .contentShape(RoundedRectangle(cornerRadius: 22))
        }
        .buttonStyle(.plain)
    }
}
