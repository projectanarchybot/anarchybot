// The voice a bot speaks with, and how it sounds (web/src/agents/VoicePick.svelte).
import AVFAudio
import AnarchyShared
import SwiftUI

/// As web/src/lib/protocol.ts lists them; the names are the same in every language.
private let voices = [
    "eve", "mary", "vera", "charles", "alba", "caro_davy", "peter_yearsley", "bill_boerst", "marius", "javert",
]

/// How many samples a second the server speaks with.
private let spokenRate = 24_000

struct VoicePick: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let voice: String
    let choose: (String) -> Void
    @State var player: AVAudioPlayer?
    @State var playing = false
    @State var failed = false

    var body: some View {
        let named = voices.map { one in
            (value: one, text: one.split(separator: "_").map { $0.capitalized }.joined(separator: " "))
        }
        Named(pages.form_voice)
        HStack(spacing: 8) {
            Pick(name: pages.form_voice, options: named, chosen: voice, choose: choose)
            IconButton(
                art: playing ? Icons.pause : Icons.play, label: playing ? words.voice_pause : pages.form_hearVoice,
                size: 44, drawn: 16, action: turn)
        }
        if failed { Failure(text: words.voice_unspeakable) }
        Note(pages.form_voiceCredits)
            .onChange(of: voice) { stop() }
            .onDisappear(perform: stop)
    }

    private func stop() {
        player?.stop()
        player = nil
        playing = false
        failed = false
    }

    private func turn() {
        if playing {
            stop()
            return
        }
        stop()
        playing = true
        let asked = voice
        Task {
            let language = words.language.hasPrefix("pt") ? "pt" : "en"
            let file = await graph.fetched("/speak/voice/\(asked)?language=\(language)", as: "voice")
            // Another voice was chosen, or it was stopped, while this one came.
            guard playing, asked == voice else { return }
            guard let file, let samples = try? Data(contentsOf: file),
                let sound = try? AVAudioPlayer(data: waveOf(samples, rate: spokenRate))
            else {
                playing = false
                failed = true
                return
            }
            // A call sets the sound up its own way, and is not to be taken over.
            if graph.call == nil { try? AVAudioSession.sharedInstance().setCategory(.playback) }
            player = sound
            sound.play()
            try? await Task.sleep(for: .seconds(sound.duration))
            if player === sound { playing = false }
        }
    }
}
