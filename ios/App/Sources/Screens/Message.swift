// A message: the person's on the right, a bot's with its face and name and, under them, what it said, the
// steps it took and what it asks.
import AnarchyShared
import SwiftUI

/// For how long a step has to last to be said beside the visor.
private let worthSaying = Duration.milliseconds(400)

struct MessageRow: View {
    @Environment(\.words) var words
    @Environment(\.locale) var locale
    let graph: Graph
    /// Nothing before the conversation began.
    let conversationId: String?
    let message: Message
    /// Nobody when the person wrote it.
    let agent: Agent?
    let queued: Bool
    let face: BotState?
    let reader: String?
    let asker: String?
    /// Who wrote, when it was one of the other people.
    let writer: String?
    /// What the person said aloud to write this message.
    var recording: Attachment?
    /// Whether it answers something said aloud.
    var spoken = false
    /// Given where one may answer this message of a bot: by the menu or by dragging.
    var reply: (() -> Void)?
    @Environment(\.pages) var pages
    @State var reporting = false

    var body: some View {
        if let agent {
            answer(of: agent).modifier(SwipeToReply(reply: reply))
        } else if let form = message.form {
            // What a form brought is from outside the house: it stands on the side of what comes in.
            FormCard(
                bot: graph.team.agent(form.agentId), form: form, at: message.at,
                running: graph.team.workspace?.runs.contains {
                    $0.conversationId == conversationId && $0.state == "running"
                } == true)
        } else {
            written
        }
    }

    private var written: some View {
        VStack(alignment: .trailing, spacing: 2) {
            if let writer { Text(writer).letters(Letters.s13).foregroundStyle(Tint.muted) }
            ForEach(message.quotes, id: \.self) { QuotedAbove(piece: $0.piece) }
            VStack(alignment: .leading, spacing: 0) {
                if let recording { Recorded(graph: graph, recording: recording) }
                Text(message.text)
                    .letters(Letters.s16)
                    .foregroundStyle(Tint.onStrong)
                    .textSelection(.enabled)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 11)
            .background(
                Tint.strong,
                in: UnevenRoundedRectangle(
                    topLeadingRadius: 22, bottomLeadingRadius: 22, bottomTrailingRadius: 8, topTrailingRadius: 22))
            if queued { Text(words.app_queued).letters(Letters.s13).foregroundStyle(Tint.muted) }
            if let reader { Text(words.readBy(reader)).letters(Letters.s13).foregroundStyle(Tint.blueInk) }
        }
        .containerRelativeFrame(.horizontal, alignment: .trailing) { width, _ in width * 0.84 }
        .frame(maxWidth: .infinity, alignment: .trailing)
    }

    private func answer(of agent: Agent) -> some View {
        // A bot is listened to once it is done writing.
        let listens = graph.team.workspace?.voice == "on" && !message.open && !message.text.isEmpty
        return VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 8) {
                BotFace(shape: agent.shape, tone: tone(agent.color), size: 30, state: face)
                Text(agent.name).letters(Letters.s15, .semibold)
                Text(words.when(message.at, locale: locale)).letters(Letters.s13).foregroundStyle(Tint.muted)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .contentShape(Rectangle())
            .contextMenu {
                if let reply { Button(pages.conversing_reply, action: reply) }
                if listens { Button(words.voice_listen) { graph.listen(to: message.id) } }
                // Anybody who reads an answer may report it, once it is whole.
                if !message.open && !message.text.isEmpty && conversationId != nil {
                    Button(pages.report_menu, systemImage: "exclamationmark.triangle") { reporting = true }
                }
            }
            .accessibilityElement(children: .combine)
            .accessibilityIdentifier("answerHead")
            .sheet(isPresented: $reporting) {
                if let conversationId {
                    ReportSheet(graph: graph, conversationId: conversationId, messageId: message.id)
                }
            }
            if let routine = message.routine { from(words.fromRoutine(routine)) }
            if let app = message.app { from(words.fromApp(app)) }
            if let asked = message.asked, let asker { from(words.askedBy(asker, asked.task)) }
            if !message.text.isEmpty { MarkdownView(text: message.text) }
            if message.open && message.approval == nil { Answering(message: message) }
            if !message.steps.isEmpty { Steps(steps: message.steps) }
            if let approval = message.approval {
                ApprovalCard(graph: graph, name: agent.name, approval: approval)
            }
            if listens { Listen(graph: graph, messageId: message.id, spoken: spoken) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func from(_ text: String) -> some View {
        Text(text).letters(Letters.s13).foregroundStyle(Tint.muted)
    }
}

/// The sign that an answer is on its way, as conversation/Answering.svelte.
private struct Answering: View {
    @Environment(\.words) private var words
    let message: Message
    @State private var said: Step?

    private var running: Step? { message.steps.last { $0.status == "running" } }

    var body: some View {
        Group {
            if let said, message.text.isEmpty {
                HStack(spacing: 10) {
                    Visor(small: true)
                    Text(words.doing(said.kind, said.target))
                        .letters(Letters.s15, .medium)
                        .foregroundStyle(Tint.greenInk)
                        .lineLimit(1)
                }
                // The list of the steps and the pill already say it to whoever cannot see.
                .accessibilityHidden(true)
            } else if message.text.isEmpty {
                Visor()
            }
        }
        .task(id: running?.id) {
            guard (try? await Task.sleep(for: worthSaying)) != nil else { return }
            said = running
        }
    }
}

/// "3 passos", which open into what each one was. One step alone is shown as it is.
private struct Steps: View {
    @Environment(\.words) private var words
    let steps: [Step]
    @State private var open = false

    var body: some View {
        if steps.count == 1, let one = steps.first {
            StepLine(step: one)
                .padding(.horizontal, 14)
                .padding(.vertical, 10)
                .boxed(radius: 16)
        } else {
            VStack(alignment: .leading, spacing: 0) {
                Button {
                    open.toggle()
                } label: {
                    HStack(spacing: 10) {
                        StepMark(status: steps.last?.status ?? "")
                        Text(words.stepsDone(steps.count)).letters().frame(maxWidth: .infinity, alignment: .leading)
                        Icon(art: Icons.chevronDown, ink: Tint.muted, size: 16)
                    }
                    .padding(.horizontal, 14)
                    .frame(minHeight: 48)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                if open {
                    VStack(spacing: 2) {
                        ForEach(steps) { StepLine(step: $0) }
                    }
                    .padding(.horizontal, 14)
                    .padding(.bottom, 10)
                }
            }
            .boxed(radius: 18)
        }
    }
}

private struct StepLine: View {
    @Environment(\.words) private var words
    @Environment(\.locale) private var locale
    let step: Step

    var body: some View {
        HStack(spacing: 10) {
            StepMark(status: step.status)
            Text("\(words.stepName(step.kind, form: step.status == "running" ? 0 : 1)) \(step.target)")
                .letters()
                .frame(maxWidth: .infinity, alignment: .leading)
            if let tookMs = step.tookMs {
                Text(took(tookMs, locale: locale)).letters(Letters.s13).foregroundStyle(Tint.muted)
            }
        }
        .frame(minHeight: 28)
        .accessibilityElement(children: .combine)
        // The mark is no text, and together with it the line would be taken for something to touch.
        .accessibilityAddTraits(.isStaticText)
    }
}

/// A ring that turns while the step runs, then how it ended.
private struct StepMark: View {
    @Environment(\.words) private var words
    let status: String
    @State private var turned = false

    var body: some View {
        Group {
            if status == "running" {
                Circle()
                    .trim(from: 0, to: 0.75)
                    .stroke(Tint.blue, lineWidth: 2)
                    .rotationEffect(.degrees(turned ? 360 : 0))
                    .padding(2)
                    .onAppear {
                        withAnimation(.linear(duration: 0.9).repeatForever(autoreverses: false)) { turned = true }
                    }
            } else {
                Icon(art: status == "done" ? Icons.check : Icons.x, ink: .white, size: 13)
                    .frame(width: 20, height: 20)
                    .background(status == "done" ? Tint.green : Tint.red, in: Circle())
            }
        }
        .frame(width: 20, height: 20)
        .accessibilityElement()
        .accessibilityLabel(words.stepStatus[status] ?? status)
    }
}
