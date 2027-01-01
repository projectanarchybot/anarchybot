// Talking instead of writing: the microphone of the box, and the recording that takes its place (web/src/voice).
// The microphone is asked for on the first use only.
import AVFAudio
import AnarchyShared
import SwiftUI

/// Shorter than this and the press was a tap: what is said goes to the field.
private let tap = Duration.milliseconds(400)
/// One file of this length is taken by the server, with room to spare, in milliseconds.
private let longest: Int64 = 600_000
private let bars = 24

/// The finger is down, a tap asked for the words in the field, or the recording goes as it is.
enum Talking {
    case hold, dictate, send
}

/// Holding it records and sends; a tap records what goes to the field.
struct MicButton: View {
    @Environment(\.words) private var words
    let talking: Talking?
    let begin: (Talking) -> Void
    let release: (_ tapped: Bool) -> Void
    @State private var pressed: ContinuousClock.Instant?

    var body: some View {
        Icon(art: Icons.mic, ink: Tint.ink, size: 20)
            .frame(width: 48, height: 48)
            .background(Tint.field, in: Circle())
            .contentShape(Circle())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { _ in
                        if pressed == nil {
                            pressed = .now
                            begin(.hold)
                        }
                    }
                    .onEnded { _ in
                        if let from = pressed, talking == .hold { release(.now - from < tap) }
                        pressed = nil
                    }
            )
            .accessibilityElement()
            .accessibilityLabel(words.talk)
            .accessibilityAddTraits(.isButton)
            // A screen reader has no holding down.
            .accessibilityAction { begin(.dictate) }
            .accessibilityIdentifier("talk")
    }
}

/// A box one may talk into. `box` draws it, given its microphone; `dictate` gets the words for the field,
/// `spoken` a recording already kept as the voice of a message of `to`, or of a new one.
struct TalkBox<Box: View>: View {
    @Environment(\.words) private var words
    let graph: Graph
    let to: String?
    let dictate: (String) -> Void
    let spoken: (_ conversationId: String, _ messageId: String, _ text: String) -> Void
    @ViewBuilder let box: (MicButton?) -> Box
    @State private var talking: Talking?
    @State private var capture: Capture?
    @State private var understanding = false
    @State private var problem = ""
    @State private var denied = false
    @State private var installing = false

    var body: some View {
        // Where the server cannot hear, and who only looks, has no microphone; nor has one during a call.
        let offered = graph.team.workspace?.voice != nil && !graph.team.watches && graph.call == nil
        VStack(spacing: 8) {
            if denied { Failure(text: words.app_noMicrophone) }
            ZStack {
                // The box stays under the recording, so that the finger on its microphone is not lost.
                box(
                    offered
                        ? MicButton(talking: talking, begin: begin) { talking = $0 ? .dictate : .send } : nil
                )
                .opacity(talking == nil ? 1 : 0)
                .accessibilityHidden(talking != nil)
                if talking != nil { recorder }
            }
        }
        .onChange(of: talking) { if talking == .send { finish() } }
        .onDisappear { close() }
        .sheet(isPresented: $installing) { VoiceSheet(graph: graph) }
    }

    /// Listens, unless something has to be answered first.
    private func begin(_ how: Talking) {
        denied = false
        guard graph.team.workspace?.voice == "on" else {
            installing = true
            return
        }
        switch AVAudioApplication.shared.recordPermission {
        case .granted:
            // Nothing sounds over what is being said.
            graph.listening.stop()
            talking = how
            capture = Capture()
            if capture == nil { problem = words.app_noMicrophone }
        case .denied: denied = true
        default:
            Task { denied = !(await AVAudioApplication.requestRecordPermission()) }
        }
    }

    private func close() {
        capture?.cancel()
        capture = nil
        talking = nil
        understanding = false
        problem = ""
    }

    private func finish() {
        guard let taken = capture else { return }
        capture = nil
        understanding = true
        guard let recording = taken.stop(), let session = graph.session else {
            problem = words.voice_unheard
            return
        }
        let asText = talking == .dictate
        let conversationId = to ?? newId()
        let messageId = newId()
        Task {
            let heard = await session.hear(
                recording, conversationId: asText ? nil : conversationId, messageId: asText ? nil : messageId)
            try? FileManager.default.removeItem(at: recording)
            let text = heard?.text.trimmingCharacters(in: .whitespacesAndNewlines)
            guard let text, !text.isEmpty else {
                problem = text == nil ? words.voice_failedToHear : words.voice_unheard
                return
            }
            if asText { dictate(text) } else { spoken(conversationId, messageId, text) }
            close()
        }
    }

    @ViewBuilder
    private var recorder: some View {
        if !problem.isEmpty {
            HStack {
                Failure(text: problem).frame(maxWidth: .infinity, alignment: .leading)
                PillButton(text: words.voice_close, fill: .quiet, height: 44) { close() }
            }
            .padding(.leading, 16)
            .padding(.trailing, 4)
            .background(Tint.redSoft, in: RoundedRectangle(cornerRadius: 18))
        } else if understanding {
            Text(words.voice_understanding)
                .letters()
                .foregroundStyle(Tint.pillMuted)
                .padding(.vertical, 20)
                .frame(maxWidth: .infinity)
                .background(Tint.pill, in: Capsule())
                .onAppear { AccessibilityNotification.Announcement(words.voice_understanding).post() }
        } else {
            recording
        }
    }

    private var recording: some View {
        let writing = talking == .dictate
        return VStack(spacing: 10) {
            HStack(spacing: 12) {
                IconButton(art: Icons.trash, label: words.voice_discard, size: 44, fill: Tint.pillField, ink: .white) {
                    close()
                }
                Wave(capture: capture, onLongest: { finish() })
                IconButton(
                    art: writing ? Icons.check : Icons.arrowUp, label: writing ? words.voice_write : words.voice_send,
                    size: 44, fill: .white, ink: inkOnLight
                ) { finish() }
                .accessibilityIdentifier("recorded")
            }
            .padding(8)
            .background(Tint.pill, in: Capsule())
            .modifier(Lit())
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier("recorder")
            Note(writing ? words.voice_pick : words.voice_release)
            if writing { PillButton(text: words.voice_asAudio, fill: .quiet, height: 44) { talking = .send } }
        }
    }
}

/// Bars as high as it was loud, side by side, and for how long it has been going.
private struct Wave: View {
    @Environment(\.words) private var words
    let capture: Capture?
    let onLongest: () -> Void
    @State private var levels = [Float](repeating: 0, count: bars)
    @State private var elapsed: Int64 = 0

    var body: some View {
        HStack(spacing: 12) {
            Bars(levels: levels, tone: Tint.pillBlue)
                .frame(height: 34)
                .frame(maxWidth: .infinity)
            Text(stopwatch(elapsed))
                .letters(Letters.s18, .medium)
                .foregroundStyle(Tint.pillGreen)
                .accessibilityLabel("\(words.voice_recording) \(stopwatch(elapsed))")
        }
        .task {
            let began = now()
            while (try? await Task.sleep(for: .milliseconds(100))) != nil {
                levels = levels.dropFirst() + [capture?.level ?? 0]
                elapsed = now() - began
                if elapsed >= longest { onLongest() }
            }
        }
    }
}
