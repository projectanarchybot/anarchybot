// A flow that runs, step by step from left to right (web/src/ui/Strip.svelte): in its conversation and on the
// first screen.
import AnarchyShared
import SwiftUI

extension TeamState {
    /// The flows that run now.
    var going: [FlowRun] { (workspace?.runs ?? []).filter { $0.state == "running" } }

    /// Who works on a flow that is shown whole, and so gets no card of its own as well.
    var onAStep: Set<String> {
        Set(going.compactMap { $0.steps.indices.contains($0.step) ? $0.steps[$0.step].agentId : nil })
    }
}

/// Over the messages of a conversation.
struct FlowStrips: View {
    let graph: Graph
    let conversationId: String?

    var body: some View {
        ForEach(graph.team.going.filter { $0.conversationId == conversationId }) {
            FlowStrip(team: graph.team, run: $0).padding(.horizontal, 16)
        }
    }
}

/// On the first screen, each with the way to its conversation.
struct RunCards: View {
    @Environment(\.words) var words
    let graph: Graph
    let way: Way

    var body: some View {
        ForEach(graph.team.going) { run in
            Card(radius: 22) {
                HStack(spacing: 8) {
                    Title(run.name, size: Letters.s16).frame(maxWidth: .infinity, alignment: .leading)
                    IconButton(art: Icons.chevronRight, label: words.homePage_open, size: 44) {
                        way.go(.chat(run.conversationId, []))
                    }
                }
                FlowStrip(team: graph.team, run: run)
            }
        }
    }
}

/// It rolls sideways when it does not fit.
private struct FlowStrip: View {
    @Environment(\.words) var words
    let team: TeamState
    let run: FlowRun

    var body: some View {
        let steps = stripOf(run, words)
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(alignment: .top, spacing: 0) {
                ForEach(Array(steps.enumerated()), id: \.offset) { at, step in
                    if at > 0 {
                        let reached = steps[at - 1].state == "done"
                        Icon(art: Icons.chevronRight, ink: reached ? Tint.greenInk : Tint.outline, size: 16)
                            .frame(width: 16, height: 48)
                    }
                    column(step)
                }
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(run.name)
    }

    private func column(_ step: StripStep) -> some View {
        VStack(spacing: 8) {
            if let agentId = step.agentId {
                let bot = team.agent(agentId)
                BotFace(shape: bot.shape, tone: tone(bot.color), size: 48, state: face(step))
                    .accessibilityLabel(bot.name)
            } else {
                Text(words.you)
                    .letters(Letters.s13, .semibold)
                    .frame(width: 48, height: 48)
                    .overlay(Circle().strokeBorder(step.waiting ? Tint.orange : Tint.outline, lineWidth: 2))
            }
            Text(step.label).letters(Letters.s14, .semibold).multilineTextAlignment(.center).lineLimit(2)
            Text(step.agentId == nil && step.state == "later" ? words.you : step.sub)
                .letters(Letters.s12, .medium)
                .foregroundStyle(ink(step))
                .multilineTextAlignment(.center)
                .lineLimit(2)
        }
        .frame(width: 76)
        .accessibilityElement(children: .combine)
    }

    private func face(_ step: StripStep) -> BotState {
        switch step.state {
        case "done": .done
        case "later": .resting
        default: step.waiting ? .waiting : .working
        }
    }

    private func ink(_ step: StripStep) -> Color {
        switch step.state {
        case "done": Tint.blueInk
        case "later": Tint.muted
        default: step.waiting ? Tint.orangeInk : Tint.greenInk
        }
    }
}
