// What a conversation keeps of a call and of a meeting that ended: what it came to, what was decided and the
// tasks the person confirms. As web/src/calls/CallCard.svelte and web/src/meetings/RecordCard.svelte.
import AnarchyShared
import SwiftUI

private let minute = 60_000.0

/// The name of what ended, when it began and its drawing.
private struct CardTop: View {
    @Environment(\.words) var words
    let title: String
    let began: Int64

    var body: some View {
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 0) {
                Title(title, size: Letters.s16)
                Note(words.writtenAt(began))
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            Icon(art: Icons.phone, ink: Tint.violet, size: 40, lit: true)
        }
    }
}

/// Opens and closes what was said during it.
private struct SeeSaid: View {
    @Environment(\.words) var words
    let open: Bool
    let toggle: () -> Void

    var body: some View {
        PillButton(text: open ? words.call_hideSaid : words.call_seeSaid, height: 44, wide: true, action: toggle)
            .accessibilityIdentifier("seeSaid")
    }
}

struct CallCard: View {
    @Environment(\.words) var words
    let call: CallRecord
    let open: Bool
    let toggle: () -> Void

    var body: some View {
        let length = Double(call.endedAt - call.startedAt) / minute
        Card {
            CardTop(
                title: length < 1 ? words.call_short : words.call_length(Int(length.rounded())),
                began: call.startedAt)
            if let summary = call.summary { Text(summary).letters() }
            ForEach(Array(call.arranged.enumerated()), id: \.offset) { _, one in
                HStack(spacing: 12) {
                    Icon(art: Icons.check, ink: .white, size: 14)
                        .frame(width: 24, height: 24)
                        .background(Tint.green, in: Circle())
                    Text(one).letters().frame(maxWidth: .infinity, alignment: .leading)
                }
                .frame(minHeight: 36)
            }
            SeeSaid(open: open, toggle: toggle)
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("callCard")
    }
}

struct RecordCard: View {
    @Environment(\.words) var words
    let graph: Graph
    let meeting: Meeting
    let open: Bool
    let toggle: () -> Void
    @State var failure = ""

    var body: some View {
        let team = graph.team
        let began = meeting.startedAt ?? 0
        let minutes = max(1, Int((Double((meeting.endedAt ?? began) - began) / minute).rounded()))
        let tasks = meeting.points.filter { $0.kind == "task" }
        let chosen = tasks.count { !$0.confirmed && $0.kept }
        let confirms = meeting.toBoard && !team.watches
        Card {
            CardTop(title: words.meetings_recordShort(minutes), began: began)
            if let summary = meeting.summary { Text(summary).letters() }
            let missed = meeting.bots.filter(\.missed).map { team.agent($0.agentId).name }
            if !missed.isEmpty {
                Note(words.meetings_unanswered(missed.formatted(.list(type: .and).locale(locale))))
            }
            decided
            asks
            if !tasks.isEmpty {
                VStack(alignment: .leading, spacing: 0) {
                    Title(words.meetings_tasks, size: Letters.s16)
                    ForEach(tasks) { point in
                        if confirms && !point.confirmed {
                            Toggle(isOn: kept(point)) { task(point) }.tint(Tint.strong).frame(minHeight: 52)
                        } else {
                            task(point).frame(minHeight: 52)
                        }
                    }
                }
            }
            Failure(text: failure)
            if confirms && chosen > 0 {
                PillButton(text: words.meetings_put(chosen), fill: .strong, wide: true) {
                    order(graph, .meetingConfirm(meeting.id), words, said: $failure)
                }
                .accessibilityIdentifier("putOnBoard")
            }
            if meeting.firstMessage != nil { SeeSaid(open: open, toggle: toggle) }
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("record")
    }

    private var locale: Locale { Locale(identifier: words.language) }

    @ViewBuilder private var decided: some View {
        let decided = meeting.points.filter { $0.kind == "decided" }
        if !decided.isEmpty {
            VStack(alignment: .leading, spacing: 0) {
                Title(words.meetings_decided, size: Letters.s16)
                ForEach(decided) { point in
                    HStack(spacing: 12) {
                        Icon(art: Icons.check, ink: Tint.greenInk, size: 18)
                        Text(point.text).letters()
                    }
                    .frame(minHeight: 40)
                }
            }
        }
    }

    @ViewBuilder private var asks: some View {
        let asks = meeting.points.filter { $0.kind == "open" }
        if !asks.isEmpty {
            VStack(alignment: .leading, spacing: 12) {
                Title(words.meetings_needsYou, size: Letters.s16)
                ForEach(asks) { OpenPoint(graph: graph, conversationId: meeting.conversationId, point: $0) }
            }
        }
    }

    private func kept(_ point: MeetingPoint) -> Binding<Bool> {
        Binding(
            get: { point.kept },
            set: { order(graph, .meetingKeep(meeting.id, point: point.id, kept: $0), words, said: $failure) })
    }

    private func task(_ point: MeetingPoint) -> some View {
        let who = point.agentId.map { graph.team.agent($0) }
        let under = [who?.name, point.due.map { words.dueDay($0) }, point.confirmed ? words.meetings_onBoard : nil]
        return HStack(spacing: 12) {
            if let who { BotFace(shape: who.shape, tone: tone(who.color), size: 32) }
            VStack(alignment: .leading, spacing: 0) {
                Text(point.text).letters(Letters.s15, .medium)
                Note(under.compactMap { $0 }.joined(separator: ", "))
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}
