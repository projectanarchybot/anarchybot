// A meeting going on: its agenda, what was put on the screen, what was agreed, who is around the table and
// what only the person can settle. As web/src/meetings at the width of a phone.
import AnarchyShared
import SwiftUI

/// Sends what the person does to a meeting, and says why when the server does not take it.
@MainActor
func order(_ graph: Graph, _ command: Command, _ words: any Words, said: Binding<String>) {
    guard let session = graph.session else { return }
    said.wrappedValue = ""
    Task { said.wrappedValue = words.refused(await session.refusal(command)) }
}

private struct PartTitle: View {
    let text: String

    var body: some View {
        Title(text, size: Letters.s16).padding(.vertical, 4)
    }
}

/// What was talked about, what is being now and what comes.
struct MeetingAgenda: View {
    @Environment(\.words) var words
    let team: TeamState
    let meeting: Meeting

    var body: some View {
        VStack(spacing: 2) {
            ForEach(Array(meeting.topics.enumerated()), id: \.element.id) { at, topic in line(topic, number: at + 1) }
        }
    }

    private func line(_ topic: Topic, number: Int) -> some View {
        let now = topic.state == "now"
        let done = topic.state == "done"
        return HStack(spacing: 12) {
            if done {
                Icon(art: Icons.check, ink: .white, size: 14)
                    .frame(width: 24, height: 24)
                    .background(Tint.green, in: Circle())
            } else {
                Text(String(number))
                    .letters(Letters.s12, .semibold)
                    .frame(minWidth: 24, minHeight: 24)
                    .overlay(Circle().strokeBorder(now ? Tint.ink : Tint.outline, lineWidth: 1.5))
            }
            VStack(alignment: .leading, spacing: 0) {
                Text(topic.title)
                    .letters(Letters.s15, now ? .semibold : .medium)
                    .foregroundStyle(done ? Tint.muted : Tint.ink)
                    .lineLimit(1)
                Text(under(topic)).letters(Letters.s13).foregroundStyle(Tint.muted).lineLimit(1)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.horizontal, 10)
        .frame(minHeight: 52)
        .background(now ? Tint.field : .clear, in: RoundedRectangle(cornerRadius: 16))
        .accessibilityElement(children: .combine)
    }

    private func under(_ topic: Topic) -> String {
        let owner = topic.agentId.map { team.agent($0).name } ?? words.meetings_everyone
        switch topic.state {
        case "now": return words.meetings_now(owner)
        case "next": return owner
        default:
            return meeting.points.first { $0.kind == "decided" && $0.topic == topic.title }?.text
                ?? "\(owner), \(words.meetings_short(topic.minutes))"
        }
    }
}

/// What was agreed on so far.
struct Agreed: View {
    @Environment(\.words) var words
    let team: TeamState
    let meeting: Meeting

    var body: some View {
        let agreed = meeting.points.filter { $0.kind != "open" }
        if agreed.isEmpty { Note(words.meetings_nothingAgreed) }
        ForEach(agreed) { point in
            let who = point.agentId.map { team.agent($0) }
            HStack(spacing: 12) {
                if let who {
                    BotFace(shape: who.shape, tone: tone(who.color), size: 36)
                } else {
                    Icon(art: Icons.check, ink: Tint.muted, size: 18).frame(width: 36, height: 36)
                }
                VStack(alignment: .leading, spacing: 0) {
                    Text(point.text).letters(Letters.s15, .medium).lineLimit(2)
                    Note(under(point, who: who)).lineLimit(1)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(minHeight: 56)
            .accessibilityElement(children: .combine)
        }
    }

    private func under(_ point: MeetingPoint, who: Agent?) -> String {
        let due = point.due.map { words.dueDay($0) }
        guard let who else { return due ?? "" }
        return due.map { words.meetings_until(who.name, $0) } ?? who.name
    }
}

/// The agenda, what was put on the screen and what was agreed, one under the other.
struct MeetingSide: View {
    @Environment(\.words) var words
    let team: TeamState
    let meeting: Meeting

    var body: some View {
        VStack(spacing: 12) {
            Card { MeetingAgenda(team: team, meeting: meeting) }
            if !meeting.shown.isEmpty {
                Card {
                    PartTitle(text: words.meetings_onScreen)
                    let blocks = meeting.shown.filter { $0.kind != "button" }
                    ForEach(Array(blocks.enumerated()), id: \.offset) { _, block in ShownBlock(block: block) }
                }
            }
            Card {
                PartTitle(text: words.meetings_agreed)
                Agreed(team: team, meeting: meeting)
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("meetingSide")
    }
}

/// One thing a bot put on the screen. A table and a chart are lines; a picture is told by its words.
private struct ShownBlock: View {
    let block: MeetingShown

    var body: some View {
        if let title = block.title { Text(title).letters(Letters.s15, .semibold) }
        if !block.text.isEmpty { Text(block.text).letters() }
        ForEach(Array(block.items.enumerated()), id: \.offset) { _, item in line(item) }
        let rows = block.rows(of: block.kind)
        ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
            HStack(spacing: 8) {
                ForEach(Array(row.enumerated()), id: \.offset) { at, cell in
                    Text(cell).letters().frame(maxWidth: .infinity, alignment: at == 0 ? .leading : .trailing)
                }
            }
            .accessibilityElement(children: .combine)
        }
        if let alt = block.alt { Text(alt).letters().foregroundStyle(Tint.muted) }
    }

    private func line(_ item: Figure) -> some View {
        HStack(spacing: 12) {
            if block.kind == "checklist" {
                Icon(art: Icons.check, ink: item.done ? Tint.green : .clear, size: 12)
                    .frame(width: 20, height: 20)
                    .overlay(Circle().strokeBorder(item.done ? Tint.green : Tint.outline, lineWidth: 2))
                Text(item.text)
                    .letters()
                    .foregroundStyle(item.done ? Tint.muted : Tint.ink)
                    .frame(maxWidth: .infinity, alignment: .leading)
            } else {
                Text(item.label).letters().frame(maxWidth: .infinity, alignment: .leading)
                if let note = item.note { Note(note, ink: ink(item.tone)) }
                Text(item.value).letters(Letters.s15, .semibold)
            }
        }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(item.done ? .isSelected : [])
    }

    private func ink(_ tone: String?) -> Color {
        switch tone {
        case "good": Tint.greenInk
        case "attention": Tint.orangeInk
        default: Tint.muted
        }
    }
}

/// What only the person settles, with the ways a bot offered to answer it.
struct OpenPoint: View {
    let graph: Graph
    let conversationId: String
    let point: MeetingPoint

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(point.text).letters(Letters.s18, .medium)
            if !graph.team.watches && !point.options.isEmpty {
                Flow(spacing: 10) {
                    ForEach(Array(point.options.enumerated()), id: \.offset) { at, option in
                        PillButton(text: option, fill: at == 0 ? .strong : .outline) {
                            let id = conversationId
                            let text = "\(point.text) \(option)"
                            graph.tell { $0.send(id, text) }
                        }
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("openPoint")
    }
}

/// Who takes part besides who speaks, and who wants to. A touch gives the floor, as saying the name does.
struct Around: View {
    @Environment(\.words) var words
    let graph: Graph
    let conversationId: String
    let meeting: Meeting
    let speaker: String

    var body: some View {
        let team = graph.team
        let others = meeting.bots.map(\.agentId).filter { $0 != speaker }.map { team.agent($0) }
        Flow(spacing: 12) {
            ForEach(others) { seat($0) }
        }
        .frame(maxWidth: .infinity)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("round")
    }

    private func seat(_ agent: Agent) -> some View {
        let hand = meeting.hands.contains(agent.id)
        let activity = graph.team.conversations[conversationId]?.activities.first { $0.agentId == agent.id }
        let step = activity?.state == "working" ? activity?.step : nil
        let under =
            hand
            ? words.meetings_wantsToSpeak
            : step.map { words.doing($0) } ?? (agent.id == meeting.chair ? words.meetings_takesNotes : agent.role)
        return Button {
            let id = conversationId
            let text = words.meetings_turnOf(agent.name)
            graph.tell { $0.send(id, text) }
        } label: {
            VStack(spacing: 6) {
                BotFace(shape: agent.shape, tone: tone(agent.color), size: 48, state: hand ? .waiting : .resting)
                    .overlay(alignment: .topTrailing) {
                        if hand {
                            Icon(art: Icons.hand, ink: inkOnLight, size: 16)
                                .frame(width: 28, height: 28)
                                .background(Tint.orange, in: Circle())
                                .offset(x: 6, y: -6)
                        }
                    }
                Text(agent.name).letters(Letters.s15, .semibold).lineLimit(1)
                Text(under)
                    .letters(Letters.s13, hand ? .medium : .regular)
                    .foregroundStyle(hand ? Tint.orangeInk : Tint.muted)
                    .lineLimit(1)
            }
            .frame(width: 74)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(graph.team.watches)
        .accessibilityElement(children: .combine)
        .accessibilityValue(hand ? words.meetings_wantsToSpeak : "")
        .accessibilityHint(words.meetings_callOn(agent.name))
    }
}

/// Where a meeting in writing is, under the title of its conversation.
struct MeetingStrip: View {
    @Environment(\.words) var words
    let graph: Graph
    let meeting: Meeting
    @State var seen = false
    @State var failure = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Note(words.place(of: meeting))
                    .lineLimit(1)
                    .frame(maxWidth: .infinity, alignment: .leading)
                IconButton(art: Icons.menu, label: words.meetings_seeAgenda, size: 44) { seen = true }
                    .overlay(Circle().strokeBorder(Tint.line))
                    .accessibilityIdentifier("seeAgenda")
            }
            if !graph.team.watches {
                HStack(spacing: 8) {
                    PillButton(text: words.meetings_pass, height: 44, wide: true) {
                        order(graph, .meetingPass(meeting.id), words, said: $failure)
                    }
                    PillButton(text: words.meetings_finish, fill: .danger, height: 44, wide: true) {
                        order(graph, .meetingEnd(meeting.id), words, said: $failure)
                    }
                    .accessibilityIdentifier("finishMeeting")
                }
            }
            Failure(text: failure)
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 6)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("meetingStrip")
        .sheet(isPresented: $seen) {
            SheetBox {
                HStack {
                    Title(words.meetings_agenda, size: Letters.s18).frame(maxWidth: .infinity, alignment: .leading)
                    IconButton(art: Icons.x, label: words.close, size: 44) { seen = false }
                }
                Note(words.meetings_left(meeting.minutesLeft))
                MeetingAgenda(team: graph.team, meeting: meeting)
                PartTitle(text: words.meetings_agreed)
                Agreed(team: graph.team, meeting: meeting)
            }
        }
    }
}
