// One conversation: what was said, what is being done now and the box to say more. A conversation not yet
// begun is its bots and the box.
import AnarchyShared
import SwiftUI

private let end = "end"
private let gap: CGFloat = 16

/// Where the reading is. It is another only when the list or its room changes size, or when an end of the list comes
/// into sight or leaves it.
struct Reading: Equatable {
    let height: CGFloat
    let room: CGFloat
    let atTop: Bool
    let atEnd: Bool

    init(_ list: GeometryProxy) {
        let place = list.frame(in: .scrollView)
        height = place.height
        room = list.bounds(of: .scrollView)?.height ?? 0
        atTop = place.minY > -gap
        atEnd = place.maxY < room + gap
    }
}

struct Chat: View {
    @Environment(\.words) var words
    let graph: Graph
    /// Nothing until the first message of a new conversation.
    @State var id: String?
    let agentIds: [String]
    @State var draft = ""
    /// A photo is to go with the first message, so the conversation has its name before it begins.
    var photo = false
    @State var early = newId()
    /// Whether what is written while a bot works waits its turn instead of being said at once.
    @State var after = false
    @State var listing = false
    /// The first message before older ones were asked for, to stay where one was reading.
    @State var oldest: String?
    /// Where the list was when it last moved or changed its size.
    @State var reading: Reading?
    /// The message the search found, until it is on screen.
    @State var seek: String?
    /// What the message being written is about, and what the last one sent was, should it be refused.
    @State var quoting: [Quote] = []
    @State var quoted: [Quote] = []
    /// What the bot is usually asked, offered after a greeting.
    @State var usual: [String] = []
    @State var keeping = false
    /// The ids of the calls and meetings whose words are shown.
    @State var opened: Set<String> = []

    private var conversation: Conversation? { id.flatMap { graph.team.conversations[$0] } }

    var body: some View {
        let team = graph.team
        let agents = (conversation?.agentIds ?? agentIds).map { team.agent($0) }
        let names = agents.map(\.name).joined(separator: ", ")
        let activities = conversation?.activities ?? []
        let working = activities.first { $0.state == "working" }
        let attachments = conversation?.attachments ?? []
        VStack(spacing: 0) {
            Header(title: title(names), under: names, opens: page(of: agents)) {
                if !attachments.isEmpty {
                    let label = "\(words.conversationMenu_attachments), \(attachments.count)"
                    IconButton(art: Icons.paperclip, label: label) { listing.toggle() }
                }
                if team.workspace?.calls == true && !team.watches && agents.count == 1, let id, let only = agents.first
                {
                    IconButton(art: Icons.phone, label: words.call_phone) {
                        Task { await graph.ring(id, only.id, from: .new) }
                    }
                    .accessibilityIdentifier("call")
                }
                if let id, !team.watches && agents.count > 1 { meetingButton(id) }
                if !team.watches && id != nil && team.workspace?.folders.isEmpty == false {
                    IconButton(art: Icons.ellipsis, label: words.conversationMenu_more) { keeping = true }
                }
                if let working, let id {
                    PillButton(text: words.stopHere, height: 40) {
                        graph.tell { $0.stopAnswer(id, agentId: working.agentId) }
                    }
                    .accessibilityIdentifier("stop")
                }
            }
            Offline(graph: graph).padding(.horizontal, 16)
            if let going { MeetingStrip(graph: graph, meeting: going) }
            if listing {
                Card {
                    ForEach(attachments) { Text($0.name).letters().lineLimit(2) }
                }
                .padding(.horizontal, 16)
            }
            FlowStrips(graph: graph, conversationId: id)
            messages(team)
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
        // The sound stops with the conversation.
        .onDisappear {
            graph.listening.stop()
            graph.tell { $0.watching(nil) }
        }
        // A refused message gives its text back to be changed.
        .onChange(of: id.flatMap { team.refused[$0] }, initial: true) { _, refused in
            if let refused, draft.isEmpty {
                draft = refused.text
                quoting = quoted
            }
        }
        .sheet(isPresented: $keeping) {
            KeepIn(team: team, current: team.workspace?.conversations.first { $0.id == id }?.folderId) { folder in
                guard let id else { return }
                graph.tell { $0.write(.moveConversation(id, folderId: folder)) }
            }
        }
    }

    private var going: Meeting? { conversation?.meetings.first { $0.state == "going" } }

    /// Marks the meeting of a group, or joins by voice the one going on.
    @ViewBuilder private func meetingButton(_ id: String) -> some View {
        if let going {
            if graph.team.workspace?.calls == true && graph.call == nil {
                IconButton(art: Icons.phone, label: words.meetings_join) {
                    Task { await graph.ring(id, going.chair, from: .new) }
                }
                .accessibilityIdentifier("joinMeeting")
            }
        } else {
            NavigationLink(value: Screen.meeting(id)) {
                Icon(art: Icons.phone, size: 20).frame(width: 48, height: 48).contentShape(Circle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(words.meetings_start)
            .accessibilityIdentifier("startMeeting")
        }
    }

    /// The page of the bot, where the conversation is with one.
    private func page(of agents: [Agent]) -> Screen? {
        agents.count == 1 ? .form("agentes", agents[0].id) : nil
    }

    private func title(_ names: String) -> String {
        if let title = conversation?.title, !title.isEmpty { return title }
        return names.isEmpty ? words.newConversation : names
    }

    private func messages(_ team: TeamState) -> some View {
        let shown = id.map { team.messages(of: $0) } ?? []
        let own = shown.last { $0.agentId == nil }?.id
        let attachments = conversation?.attachments ?? []
        let recordings = Dictionary(attachments.compactMap { file in file.saidIn.map { ($0, file) } }) { _, last in
            last
        }
        let spoken = answeringAloud(shown, recordings: recordings)
        let rows = conversation?.thread(shown, open: opened) ?? shown.map(ThreadRow.said)
        return ScrollViewReader { scroll in
            ScrollView {
                // Not a lazy one: that guesses the height of what it has not drawn, which left a request out of
                // sight and once kept the app busy for good. A page has few messages.
                VStack(spacing: gap) {
                    ForEach(rows) { row in
                        switch row {
                        case .said(let message):
                            MessageRow(
                                graph: graph, conversationId: id, message: message,
                                agent: message.agentId.map { team.agent($0) },
                                queued: team.queued.contains(message.id), face: face(of: message),
                                reader: message.readBy.map { team.agent($0).name },
                                asker: message.asked.map { team.agent($0.agentId).name },
                                writer: message.agentId == nil ? team.otherPerson(message.by) : nil,
                                recording: recordings[message.id], spoken: spoken.contains(message.id),
                                reply: replying(to: message, team)
                            )
                            .id(message.id)
                            ServiceOffers(graph: graph, conversationId: id, messageId: message.id)
                        case .call(let call):
                            CallCard(call: call, open: opened.contains(call.id)) { toggle(call.id) }.id(row.id)
                        case .meeting(let meeting, _, _):
                            RecordCard(graph: graph, meeting: meeting, open: opened.contains(meeting.id)) {
                                toggle(meeting.id)
                            }
                            .id(row.id)
                        }
                    }
                    Color.clear.frame(height: 1).id(end)
                }
                .padding(.horizontal, 16)
                .padding(.top, gap)
                .onGeometryChange(for: Reading.self, of: { Reading($0) }) { now in
                    let before = reading ?? now
                    reading = now
                    // Who reads the end goes on reading it, whatever grew or shrank.
                    if before.atEnd && (before.height, before.room) != (now.height, now.room) {
                        scroll.scrollTo(end, anchor: .bottom)
                    }
                    if now.atTop && (!before.atTop || now.atEnd) { older(than: shown.first?.id) }
                }
            }
            .defaultScrollAnchor(.bottom)
            .scrollDismissesKeyboard(.interactively)
            .accessibilityIdentifier("messages")
            // One's own message is followed to the end, wherever the reading was.
            .onChange(of: own) { scroll.scrollTo(end, anchor: .bottom) }
            .onChange(of: shown.first?.id) {
                if let oldest { scroll.scrollTo(oldest, anchor: .top) }
                oldest = nil
            }
            // What the search found is shown, bringing what came before it until it is there.
            .task(id: [seek ?? "", shown.first?.id ?? ""]) {
                guard let seek else { return }
                if shown.contains(where: { $0.id == seek }) {
                    // Said during a call or a meeting that is closed: they are opened to show it.
                    if !rows.contains(where: { $0.id == seek }) {
                        let cards = (conversation?.calls.map(\.id) ?? []) + (conversation?.meetings.map(\.id) ?? [])
                        opened.formUnion(cards)
                    }
                    // Once the list has been laid out with it.
                    await Task.yield()
                    scroll.scrollTo(seek, anchor: .center)
                    self.seek = nil
                } else {
                    older(than: shown.first?.id)
                }
            }
        }
    }

    private func toggle(_ card: String) {
        opened.formSymmetricDifference([card])
    }

    /// The answers to what was asked aloud show their button to be heard.
    private func answeringAloud(_ shown: [Message], recordings: [String: Attachment]) -> Set<String> {
        var aloud = false
        var answers: Set<String> = []
        for one in shown {
            if one.agentId == nil {
                aloud = recordings[one.id] != nil
            } else if aloud {
                answers.insert(one.id)
            }
        }
        return answers
    }

    private func replying(to message: Message, _ team: TeamState) -> (() -> Void)? {
        let can = id != nil && !team.watches && message.agentId != nil && !message.open && !message.text.isEmpty
        return can ? { quoting = quoting.replying(to: message) } : nil
    }

    private func older(than messageId: String?) {
        guard let id, let messageId, conversation?.hasOlder == true, oldest != messageId else { return }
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
            ForEach(team.sending.filter { $0.conversationId == id ?? early }, id: \.self) { file in
                sending(file)
            }
            if let problem = graph.callProblem, problem.conversationId == id {
                CallFailure(text: problem.text)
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
            let greeted = greetedIn(conversation?.messages ?? [])
            if id != nil && !team.watches && working == nil && draft.isEmpty && greeted != nil {
                ForEach(usual, id: \.self) { asked in
                    Suggestion(text: asked) { say(asked, working: nil) }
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
            if team.workspace?.botsPaused == true && !team.watches { PausedNotice(graph: graph) }
            Quotes(quoting: quoting) { dropped in quoting.removeAll { $0 == dropped } }
            let target = id ?? (photo ? early : nil)
            TalkBox(
                graph: graph, to: target, dictate: { draft = dictated(draft, $0) },
                spoken: { made, messageId, text in say(text, as: messageId, in: made, working: working) }
            ) { mic in
                AskBox(text: $draft, conversationId: target, graph: graph, mic: mic, attaching: photo) {
                    send(working: working)
                }
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 4)
        .task(id: greetedIn(conversation?.messages ?? [])) {
            usual = []
            guard let id, greetedIn(conversation?.messages ?? []) != nil else { return }
            usual = await graph.session?.usual(id) ?? []
        }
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
        say(text, working: working)
    }

    /// Sends `text`, as the message `messageId` of the conversation `made` when it was said aloud and the
    /// server already keeps its sound under those names.
    private func say(_ text: String, as messageId: String = newId(), in made: String? = nil, working: Activity?) {
        if let id {
            let steer = after ? nil : working?.agentId
            let about = quoting
            quoted = about
            quoting = []
            graph.tell { $0.send(id, text, steer: steer, id: messageId, quotes: about) }
        } else {
            let agentIds = agentIds
            let begun = made ?? early
            graph.tell { $0.create(agentIds, text, conversationId: begun, id: messageId) }
            id = begun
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
