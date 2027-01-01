// Hearing what a bot wrote, and what the person recorded (web/src/voice).
import AnarchyShared
import SwiftUI

/// Bytes of a recording in one millisecond.
private let bytesInMs = Int64(heardRate * 2 / 1000)

/// The look of a sound, not its own: a shape that says it is one.
private func shape(_ count: Int) -> [Float] {
    (0..<count).map { 0.3 + Float($0 * 7 % 10) / 14 }
}

/// Bars as high as it was loud, side by side.
struct Bars: View {
    let levels: [Float]
    let tone: Color

    var body: some View {
        Canvas { space, size in
            let step = size.width / Double(levels.count)
            for (at, level) in levels.enumerated() {
                let tall = max(size.height * Double(level), step / 2)
                let bar = CGRect(x: Double(at) * step, y: (size.height - tall) / 2, width: step / 2, height: tall)
                space.fill(Path(roundedRect: bar, cornerRadius: step / 4), with: .color(tone))
            }
        }
        .accessibilityHidden(true)
    }
}

extension Graph {
    /// Starts what a bot wrote sounding, or pauses it.
    func listen(to messageId: String) {
        let language = words.language.hasPrefix("pt") ? "pt" : "en"
        listening.play(messageId, path: "/speak/\(messageId)?language=\(language)", session: session)
    }
}

/// Under an answer. `spoken`: the question was spoken, so the button is in sight; otherwise it is behind a long
/// press on the name of the bot.
struct Listen: View {
    @Environment(\.words) private var words
    let graph: Graph
    let messageId: String
    let spoken: Bool

    var body: some View {
        let player = graph.listening
        if player.playing == messageId {
            HStack(spacing: 12) {
                IconButton(
                    art: player.paused ? Icons.play : Icons.pause,
                    label: player.paused ? words.voice_resume : words.voice_pause, size: 44, drawn: 16,
                    fill: Tint.strong, ink: Tint.onStrong
                ) { graph.listen(to: messageId) }
                Bars(levels: shape(14), tone: Tint.violet).frame(width: 96, height: 20)
                Elapsed(player: player).letters(Letters.s13).foregroundStyle(Tint.muted)
            }
            .padding(.leading, 2)
            .padding(.trailing, 16)
            .frame(minHeight: 48)
            .boxed(radius: 24, fill: Tint.card)
        } else if spoken {
            Button {
                graph.listen(to: messageId)
            } label: {
                HStack(spacing: 8) {
                    Icon(art: Icons.volume, ink: Tint.ink, size: 16)
                    Text(words.voice_listen).letters(Letters.s15, .medium)
                }
                .padding(.horizontal, 16)
                .frame(minHeight: 48)
                .boxed(radius: 24)
                .contentShape(Capsule())
            }
            .buttonStyle(.plain)
            .accessibilityIdentifier("listen")
        }
        if player.failed == messageId { Failure(text: words.voice_unspeakable) }
    }
}

/// A recording of the person, above what was understood of it, in the bubble of the message.
struct Recorded: View {
    @Environment(\.words) private var words
    let graph: Graph
    let recording: Attachment

    var body: some View {
        let player = graph.listening
        let current = player.playing == recording.id
        let playing = current && !player.paused
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 12) {
                IconButton(
                    art: playing ? Icons.pause : Icons.play, label: playing ? words.voice_pause : words.voice_play,
                    size: 44, drawn: 16, fill: Tint.onStrong, ink: Tint.strong
                ) {
                    player.play(
                        recording.id, path: "/files/\(recording.id)", skip: waveHeader, session: graph.session)
                }
                Bars(levels: shape(18), tone: Tint.onStrong).frame(height: 26)
                Group {
                    if current {
                        Elapsed(player: player)
                    } else {
                        Text(stopwatch(max(0, recording.bytes - Int64(waveHeader)) / bytesInMs))
                    }
                }
                .letters(Letters.s13)
                .foregroundStyle(Tint.onStrong)
            }
            .frame(width: 240)
            if player.failed == recording.id {
                Text(words.voice_unspeakable).letters(Letters.s13).foregroundStyle(Tint.onStrong)
            }
        }
        .padding(.bottom, 8)
    }
}

/// For how long it has sounded, counting.
private struct Elapsed: View {
    let player: Listening

    var body: some View {
        TimelineView(.periodic(from: .now, by: 0.5)) { _ in Text(stopwatch(player.elapsed())) }
    }
}
