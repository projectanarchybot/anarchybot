// What the voice is, what it downloads to the server and how far that is (web/src/voice/VoiceDialog.svelte).
import AnarchyShared
import SwiftUI

/// How far a download is, in this many bars.
private let steps = 20
private let local: Set<String> = ["localhost", "127.0.0.1", "::1"]

struct VoiceSheet: View {
    @Environment(\.words) var words
    @Environment(\.dismiss) var dismiss
    let graph: Graph

    private var english: Bool { !words.language.hasPrefix("pt") }

    var body: some View {
        let status = graph.team.answer(Questions.voice)
        SheetBox(title: words.voice_title) {
            VStack(spacing: 10) {
                BotFace(shape: "petals", tone: tone("violet"), size: 120, state: .listening)
                Text(words.voice_headline).letters(Letters.s22, .semibold).multilineTextAlignment(.center)
                let host = graph.session.flatMap { URL(string: $0.server.origin)?.host() }
                Note(words.voice_runs(local.contains(host ?? "")))
                    .multilineTextAlignment(.center)
            }
            .frame(maxWidth: .infinity)
            ForEach((status?.parts ?? []).filter { english || $0.kind != "english" }, id: \.kind) { part($0) }
            if let status { state(status) }
        }
        // Asked for as long as this is open: a download says by itself how far it is to nobody.
        .task {
            while !Task.isCancelled {
                graph.tell { $0.read(Questions.voice) }
                try? await Task.sleep(for: .seconds(1))
            }
        }
    }

    private func part(_ part: VoicePart) -> some View {
        let (art, name, by): (Art, String, String) =
            switch part.kind {
            case "hearing": (Icons.mic, words.voice_hearing, words.voice_hearingBy)
            case "speaking": (Icons.volume, words.voice_speaking, words.voice_speakingBy)
            case "live": (Icons.phone, words.voice_live, words.voice_liveBy)
            default: (Icons.languages, words.voice_english, words.voice_englishBy)
            }
        return HStack(spacing: 12) {
            Icon(art: art, size: 28)
            VStack(alignment: .leading, spacing: 2) {
                Text(name).letters(Letters.s15, .semibold)
                Note("\(words.voice_size(Int(part.bytes))). \(by)")
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder
    private func state(_ status: VoiceStatus) -> some View {
        switch status.state {
        case "on":
            Text(words.voice_on).letters(Letters.s15, .medium)
        case "unable":
            Failure(text: words.voice_unable[status.why ?? ""] ?? "")
        case "installing":
            Segments(
                done: status.total == 0 ? 0 : Int(status.done * Int64(steps) / status.total), total: steps,
                tone: Tint.blue)
            Note(words.voice_getting(Int(status.done), Int(status.total)))
            if graph.team.owns {
                PillButton(text: words.voice_cancel, fill: .quiet, wide: true) { tell(.voiceCancel()) }
            }
        default:
            Failure(text: status.failed.flatMap { words.voice_failed[$0] } ?? "")
            if graph.team.owns {
                Submit(text: words.voice_get) { tell(.voiceInstall(english: english)) }
                PillButton(text: words.voice_notNow, fill: .quiet, wide: true) { dismiss() }
            } else {
                Note(words.voice_ownerOnly)
            }
        }
    }

    private func tell(_ command: Command) {
        Task {
            _ = await graph.turned(command, asking: Questions.voice)
        }
    }
}
