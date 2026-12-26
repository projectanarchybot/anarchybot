// The screens of a call with a bot: the call, the one that rings, the line of the one going on while the
// person looks elsewhere and that of the one on another device. As web/src/calls at the width of a phone.
import AnarchyShared
import SwiftUI

private let widest = 320.0
private let smallest = 96.0
private let subtitle = LetterSize(20, 28)
private let ringingLetters = LetterSize(24, 34)
/// How long an answered request stays on screen, to show what it was answered with.
private let answeredFor = Duration.seconds(3)

/// What covers the app while there is a call that is not put away.
struct CallCover: View {
    let graph: Graph

    var body: some View {
        ZStack {
            if let call = graph.call {
                if call.ringing {
                    RingingScreen(graph: graph, call: call)
                } else {
                    CallScreen(graph: graph, call: call)
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Tint.window.ignoresSafeArea())
        .foregroundStyle(Tint.ink)
        .veiled()
    }
}

private struct CallScreen: View {
    @Environment(\.words) var words
    @Environment(\.dynamicTypeSize) var letters
    let graph: Graph
    let call: LiveCall
    @State var writing = false
    @State var draft = ""

    var body: some View {
        let team = graph.team
        let agent = team.agent(call.agentId)
        VStack(spacing: 0) {
            header(agent)
            GeometryReader { room in
                let share = letters.isAccessibilitySize ? 0.4 : 0.7
                let side = min(widest, Double(room.size.width) - 56, max(smallest, Double(room.size.height) * share))
                ScrollView {
                    VStack(spacing: 20) {
                        VStack(spacing: 20) {
                            CallFace(agent: agent, call: call, side: side)
                            said
                        }
                        .frame(maxWidth: .infinity, minHeight: room.size.height - 24)
                        if !call.talk.shown.isEmpty { shown }
                    }
                    .padding(.horizontal, 16)
                    .padding(.vertical, 12)
                }
                .accessibilityIdentifier("callBody")
            }
            footer(agent)
        }
    }

    private func header(_ agent: Agent) -> some View {
        HStack(spacing: 8) {
            IconButton(art: Icons.chevronDown, label: words.call_minimize, size: 44, drawn: 22) {
                call.minimized = true
            }
            .accessibilityIdentifier("minimizeCall")
            VStack(spacing: 0) {
                Text(agent.name).letters(Letters.s16, .semibold).lineLimit(1).accessibilityAddTraits(.isHeader)
                Group {
                    if let since = call.since { Watch(since: since) } else { Text(stopwatch(0)) }
                }
                .letters(Letters.s13)
                .foregroundStyle(Tint.muted)
            }
            .frame(maxWidth: .infinity)
            Color.clear.frame(width: 44, height: 44)
        }
        .padding(.horizontal, 12)
        .frame(minHeight: 60)
    }

    /// What is said, under how the call stands where the face does not say it.
    private var said: some View {
        let talk = call.talk
        let how = call.held ? "onHold" : talk.state
        return VStack(spacing: 20) {
            if how == "calling" || how == "onHold" {
                Text(words.call_states[how] ?? "")
                    .letters(Letters.s13, .medium)
                    .foregroundStyle(Tint.muted)
                    .accessibilityAddTraits(.updatesFrequently)
                    .accessibilityIdentifier("callState")
            }
            // Read by the eyes only: the voice is saying it.
            VStack(spacing: 0) {
                Text(talk.current?.text ?? talk.said).letters(subtitle, .medium)
                if let next = talk.next {
                    Text(next.text).letters(subtitle, .medium).foregroundStyle(Tint.muted)
                }
            }
            .multilineTextAlignment(.center)
            .accessibilityHidden(true)
            if let minutes = talk.endingSoon {
                Text(words.call_endingSoon(minutes)).letters(Letters.s13).foregroundStyle(Tint.muted)
            }
        }
    }

    /// What was put on the screen to be read.
    private var shown: some View {
        Card(radius: 20) {
            Text(words.call_onScreen).letters(Letters.s16, .semibold)
            MarkdownView(text: call.talk.shown)
        }
        .accessibilityIdentifier("onScreen")
    }

    private func footer(_ agent: Agent) -> some View {
        VStack(spacing: 12) {
            if !graph.team.watches { Requested(graph: graph, call: call) }
            if call.talk.muted && call.talk.unheard { unheard(agent) }
            if writing {
                AskBox(text: $draft) { send() }
            }
            Island {
                Control(
                    art: call.talk.muted ? Icons.micOff : Icons.mic,
                    label: call.talk.muted ? words.call_muted : words.call_mic, on: call.talk.muted
                ) { call.mute() }
                .accessibilityIdentifier("mute")
                Control(art: Icons.keyboard, label: words.call_write, on: writing) { writing.toggle() }
                    .accessibilityIdentifier("callWrite")
                Control(art: Icons.phoneOff, label: words.call_hangUp, fill: Tint.red) { call.hangUp() }
                    .accessibilityIdentifier("hangUp")
            }
        }
        .padding(.horizontal, 12)
        .padding(.bottom, 16)
    }

    private func unheard(_ agent: Agent) -> some View {
        HStack(spacing: 10) {
            Icon(art: Icons.micOff, ink: Tint.orangeInk, size: 20)
            VStack(alignment: .leading, spacing: 0) {
                Text(words.call_noSound).letters(Letters.s15, .semibold)
                Text(words.call_notHeard(agent.name)).letters(Letters.s13).foregroundStyle(Tint.muted)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            PillButton(text: words.call_unmute, fill: .strong, height: 44) { call.mute() }
        }
        .padding(.leading, 16)
        .padding([.trailing, .vertical], 8)
        .boxed(radius: 30, edge: Tint.orange)
        .onAppear { AccessibilityNotification.Announcement(words.call_noSound).post() }
    }

    private func send() {
        let text = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        draft = ""
        let id = call.conversationId
        let agentId = call.agentId
        let answering = graph.team.conversations[id]?.activities
            .contains { $0.agentId == agentId && $0.state == "working" }
        graph.tell { $0.send(id, text, steer: answering == true ? agentId : nil) }
    }
}

/// The request the bot makes during the call, on screen so that a yes said may answer it.
private struct Requested: View {
    let graph: Graph
    let call: LiveCall
    @State var kept: String?

    var body: some View {
        let message = graph.team.conversations[call.conversationId]?.messages.last { $0.approval != nil }
        let approval = message?.approval
        VStack(spacing: 0) {
            if let approval, approval.id == kept {
                let name = graph.team.agent(message?.agentId ?? call.agentId).name
                ApprovalCard(graph: graph, name: name, approval: approval)
            }
        }
        .task(id: [approval?.id, approval?.answer]) {
            guard let approval else { return }
            if approval.answer == nil {
                kept = approval.id
                call.cardShown(approval.id)
            } else {
                guard (try? await Task.sleep(for: answeredFor)) != nil else { return }
                kept = nil
            }
        }
    }
}

/// The bot that is heard, with echoes that move with the voice. How the call stands is written beside it.
private struct CallFace: View {
    @Environment(\.accessibilityReduceMotion) private var still
    let agent: Agent
    var call: LiveCall?
    let side: Double

    var body: some View {
        let state = call?.talk.state ?? "speaking"
        let speaking = state == "speaking"
        let moving = call != nil && !still && state != "onHold" && call?.talk.muted != true
        // Each echo of the shape with its share of the face and how strong it is.
        let echoes: [(share: Double, strength: Double)] =
            speaking ? [(0.98, 0.09), (0.8, 0.14), (0.62, 0.22)] : [(0.6, 0.14), (0.53, 0.22)]
        TimelineView(.animation(minimumInterval: speaking ? 0.066 : 0.25, paused: !moving)) { _ in
            let level = moving ? Double(call?.level(speaking: speaking) ?? 0) : 0
            ZStack {
                ForEach(Array(echoes.enumerated()), id: \.offset) { index, echo in
                    BotBody(shape: agent.shape, tone: tone(agent.color), size: side * echo.share)
                        .scaleEffect(1 + level * 0.08 * Double(echoes.count - index))
                        .opacity(echo.strength)
                }
                BotFace(
                    shape: agent.shape, tone: tone(agent.color), size: side * 0.46,
                    state: state == "thinking" ? .thinking : .listening)
            }
            .animation(.linear(duration: 0.075), value: level)
        }
        .frame(width: side, height: side)
        .accessibilityHidden(true)
    }
}

/// The black pill of the web, with the light around it, that holds the round buttons.
private struct Island<Controls: View>: View {
    @ViewBuilder let controls: Controls

    var body: some View {
        HStack(alignment: .top, spacing: 0) { controls }
            .padding(.horizontal, 8)
            .padding(.vertical, 18)
            .frame(maxWidth: .infinity)
            .background(Tint.pill, in: RoundedRectangle(cornerRadius: 40))
            .modifier(Lit(radius: 42))
            // The names stop growing where their words would break in two.
            .dynamicTypeSize(...DynamicTypeSize.xxLarge)
    }
}

/// A round button of the island, with its name under it. `on` where it stays on or off.
private struct Control: View {
    let art: Art
    let label: String
    var fill = Tint.pillField
    var on: Bool?
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            VStack(spacing: 6) {
                Icon(art: art, ink: on == true ? inkOnLight : .white, size: 22)
                    .frame(width: 60, height: 60)
                    .background(on == true ? .white : fill, in: Circle())
                Text(label)
                    .letters(Letters.s12, .medium)
                    .foregroundStyle(Tint.pillMuted)
                    .multilineTextAlignment(.center)
                    .lineLimit(2)
            }
            .frame(maxWidth: .infinity)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(label)
        .accessibilityAddTraits(on == true ? .isSelected : [])
    }
}

/// A bot calls: who it is, and nothing of what about, until the person answers.
private struct RingingScreen: View {
    @Environment(\.words) var words
    let graph: Graph
    let call: LiveCall

    var body: some View {
        let agent = graph.team.agent(call.agentId)
        VStack(spacing: 20) {
            VStack(spacing: 20) {
                CallFace(agent: agent, side: widest)
                Text(words.call_ringing(agent.name))
                    .letters(ringingLetters, .medium)
                    .multilineTextAlignment(.center)
                    .accessibilityIdentifier("ringing")
            }
            .frame(maxHeight: .infinity)
            Island {
                Control(art: Icons.phoneOff, label: words.call_notNow, fill: Tint.red) { call.hangUp() }
                    .accessibilityIdentifier("notNow")
                Control(art: Icons.phone, label: words.call_answer, fill: Tint.green) {
                    Task { await graph.answer() }
                }
                .accessibilityIdentifier("answer")
            }
            .frame(width: 240)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 24)
        .frame(maxWidth: .infinity)
        .background(Tint.panel.ignoresSafeArea())
    }
}

/// Over every screen: the call that goes on here while the person looks at something else, or the one on
/// another device, which can be brought to this one.
struct CallStrip: View {
    @Environment(\.words) var words
    let graph: Graph

    var body: some View {
        if let call = graph.call {
            if call.minimized && !call.ringing { here(call).padding(.horizontal, 12).padding(.vertical, 4) }
        } else if let ongoing = graph.team.phone.ongoing {
            elsewhere(ongoing).padding(.horizontal, 12).padding(.vertical, 4)
        }
    }

    private func here(_ call: LiveCall) -> some View {
        let agent = graph.team.agent(call.agentId)
        return line(agent) {
            Text(words.call_ongoing(agent.name)).letters(Letters.s15, .semibold).lineLimit(2)
            HStack(spacing: 4) {
                Text(words.call_states[call.talk.state] ?? "")
                if let since = call.since { Watch(since: since) }
            }
            .letters(Letters.s13)
            .foregroundStyle(Tint.pillMuted)
            .lineLimit(1)
        } actions: {
            IconButton(art: Icons.phone, label: words.call_back, size: 44, ink: .white) { call.minimized = false }
                .accessibilityIdentifier("backToCall")
            IconButton(art: Icons.phoneOff, label: words.call_hangUp, size: 44, ink: .white) { call.hangUp() }
        }
        .background(Tint.pill, in: Capsule())
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("callBar")
    }

    private func elsewhere(_ ongoing: Ongoing) -> some View {
        let agent = graph.team.agent(ongoing.agentId)
        return line(agent) {
            Text(ongoing.phone ? words.call_onPhone : words.call_onComputer).letters(Letters.s15, .semibold)
            Watch(since: ongoing.since).letters(Letters.s13).foregroundStyle(Tint.pillGreen)
        } actions: {
            PillButton(text: words.call_bringHere, fill: .light, height: 44) {
                let from = CallFrom.elsewhere(ongoing.id, since: ongoing.since)
                Task { await graph.ring(ongoing.conversationId, ongoing.agentId, from: from) }
            }
        }
        .background(Tint.pill, in: Capsule())
        .modifier(Lit())
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("elsewhere")
    }

    /// The face of who is on, what is said of it and what can be done, in white on the black pill.
    private func line(
        _ agent: Agent, @ViewBuilder said: () -> some View, @ViewBuilder actions: () -> some View
    ) -> some View {
        HStack(spacing: 12) {
            BotFace(shape: agent.shape, tone: tone(agent.color), size: 40, state: .listening)
            VStack(alignment: .leading, spacing: 0, content: said)
                .foregroundStyle(.white)
                .frame(maxWidth: .infinity, alignment: .leading)
            actions()
        }
        .padding(8)
    }
}
