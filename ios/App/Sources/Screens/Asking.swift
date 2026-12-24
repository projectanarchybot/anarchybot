// A request of a bot: on the first screen and the list of requests as a card with "Ler", in its conversation
// with "Recusar", as the web on a phone.
import AnarchyShared
import SwiftUI

/// A sign in, a payment or a confirmation is written in a form, and a place told, in what the app does not
/// have.
private let written: Set = ["signIn", "pay", "confirm", "location"]
/// What only the person does, by writing it or by taking over the browser: never just allowed.
private let byHand = written.union(["handover"])
/// Nothing to allow for good: there is no identical request to come.
private let once = byHand.union(["step", "details", "adjust", "plan"])
/// From how close to the end the time left is said, in minutes.
private let soon: Int64 = 15

/// What the person answers for, whole however long.
private struct CommandBox: View {
    let text: String

    var body: some View {
        ScrollView([.horizontal, .vertical]) {
            Text(text).letters(Letters.s13, mono: true).padding(.horizontal, 16).padding(.vertical, 12)
        }
        .frame(maxWidth: .infinity, maxHeight: 200, alignment: .leading)
        .fixedSize(horizontal: false, vertical: true)
        .background(Tint.field, in: RoundedRectangle(cornerRadius: 14))
    }
}

/// Sends the answer once, and lets it be chosen again when the server does not take it.
@MainActor @Observable
final class Answer {
    private(set) var sent = false
    private(set) var failed = ""

    func say(_ answer: String, to approvalId: String, adding text: String = "", graph: Graph, words: any Words) {
        guard let session = graph.session else { return }
        sent = true
        failed = ""
        Task {
            let adding = text.trimmingCharacters(in: .whitespacesAndNewlines)
            if let reason = await session.answer(approvalId, answer, adding: adding) {
                sent = false
                failed = words.refusal[reason] ?? reason
            }
        }
    }
}

struct RequestCards: View {
    let graph: Graph
    let way: Way

    var body: some View {
        let requests = graph.team.workspace?.requests ?? []
        ForEach(Array(requests.enumerated()), id: \.element.approval.id) { at, request in
            RequestCard(
                graph: graph, agent: graph.team.agent(request.agentId), approval: request.approval, first: at == 0
            ) {
                way.go(.chat(request.conversationId, [request.agentId]))
            }
        }
    }
}

private struct RequestCard: View {
    @Environment(\.words) private var words
    let graph: Graph
    let agent: Agent
    let approval: Approval
    let first: Bool
    let open: () -> Void
    @State private var answer = Answer()

    var body: some View {
        let minutes = max(0, (approval.expiresAt - now()) / 60_000)
        let left = approval.expiresAt > 0 && minutes < soon ? words.requests_expiresIn(Int(minutes)) : nil
        Card(edge: first ? Tint.orange : Tint.line) {
            HStack(spacing: 12) {
                BotFace(shape: agent.shape, tone: tone(agent.color), size: 44, state: .waiting)
                VStack(alignment: .leading, spacing: 0) {
                    Text(words.request(approval.kind)).letters(Letters.s16, .semibold)
                    Text([agent.name, left?.lowercased()].compactMap(\.self).joined(separator: ", "))
                        .letters(Letters.s13)
                        .foregroundStyle(Tint.muted)
                        .lineLimit(2)
                }
            }
            let what = approval.command ?? approval.target
            if !what.isEmpty { CommandBox(text: what) }
            Failure(text: answer.failed)
            HStack(spacing: 8) {
                PillButton(text: words.requests_read, wide: true, action: open)
                // Who only looks reads it in its conversation.
                if !byHand.contains(approval.kind) && !graph.team.watches {
                    let allow =
                        approval.kind == "press" ? words.send : approval.kind == "step" ? words.goOn : words.authorize
                    PillButton(text: allow, fill: .strong, wide: true) {
                        answer.say("once", to: approval.id, graph: graph, words: words)
                    }
                    .disabled(answer.sent)
                    .accessibilityIdentifier("allow")
                }
            }
            // Away from its conversation, only to who turned the advanced mode on.
            if graph.team.advanced && !once.contains(approval.kind) && !graph.team.watches {
                ForGood(approval: approval, sent: answer.sent) {
                    answer.say($0, to: approval.id, graph: graph, words: words)
                }
            }
        }
    }
}

/// Reaches further than yes and no, so it stands apart from them.
private struct ForGood: View {
    @Environment(\.words) private var words
    let approval: Approval
    let sent: Bool
    let say: (String) -> Void

    var body: some View {
        Flow {
            PillButton(text: words.authorizeTurn, fill: .quiet, height: 44) { say("turn") }
            if !approval.eachTime {
                PillButton(text: words.authorizeAlways, fill: .quiet, height: 44) { say("always") }
            }
        }
        .disabled(sent)
        .frame(maxWidth: .infinity)
    }
}

/// The same request inside its conversation.
struct ApprovalCard: View {
    @Environment(\.words) var words
    let graph: Graph
    let name: String
    let approval: Approval
    @State var answer = Answer()
    /// What the person adds to the step of a flow they let go on.
    @State var added = ""

    var body: some View {
        let step = approval.kind == "step"
        Card(edge: Tint.orange) {
            VStack(alignment: .leading, spacing: 0) {
                Text(words.wants(name, words.requestNames[approval.kind] ?? approval.kind))
                    .letters(Letters.s16, .semibold)
                if let reason = approval.reason { Text(reason).letters(Letters.s13).foregroundStyle(Tint.muted) }
            }
            let what = approval.command ?? approval.target
            if !what.isEmpty { CommandBox(text: what) }
            Failure(text: answer.failed)
            if let answered = approval.answer {
                Text(words.answers[answered] ?? answered).letters().foregroundStyle(Tint.muted)
            } else {
                if written.contains(approval.kind) {
                    Text(words.app_fillInBrowser).letters(Letters.s13).foregroundStyle(Tint.muted)
                }
                if !graph.team.watches {
                    if step { PillField(hint: words.addForStep, text: $added) }
                    HStack(spacing: 8) {
                        choice(step ? words.stopHere : words.refuse, "refuse", .outline)
                            .accessibilityIdentifier("refuse")
                        if !byHand.contains(approval.kind) {
                            choice(step ? words.goOn : words.authorize, "once", .strong)
                                .accessibilityIdentifier("allow")
                        }
                    }
                    if !once.contains(approval.kind) {
                        ForGood(approval: approval, sent: answer.sent) { say($0) }
                    }
                }
            }
        }
    }

    private func choice(_ text: String, _ value: String, _ fill: Fill) -> some View {
        PillButton(text: text, fill: fill, wide: true) { say(value) }
            .disabled(answer.sent)
    }

    private func say(_ value: String) {
        answer.say(value, to: approval.id, adding: added, graph: graph, words: words)
    }
}
