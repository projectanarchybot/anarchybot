// The microphone while something is recorded to be sent: what it hears goes to a file as it comes.
import AVFAudio
import AnarchyShared
import Foundation

/// The file and how loud it is are touched on a queue of their own.
final class Capture: @unchecked Sendable {
    private let queue = DispatchQueue(label: "anarchy.recording")
    private let engine = AVAudioEngine()
    private let file: WaveFile
    private var loud: Float = 0

    /// Nothing when there is no microphone to be had.
    init?() {
        let url = URL.temporaryDirectory.appending(path: "gravacao-\(newId()).wav")
        let session = AVAudioSession.sharedInstance()
        guard (try? session.setCategory(.playAndRecord, mode: .default, options: .defaultToSpeaker)) != nil,
            (try? session.setActive(true)) != nil, let file = try? WaveFile(url)
        else { return nil }
        self.file = file
        let input = engine.inputNode
        let taken = input.outputFormat(forBus: 0)
        // A format of nothing, as on a machine without a microphone, ends the app if tapped.
        guard taken.sampleRate > 0, taken.channelCount > 0, let microphone = Microphone(rate: taken.sampleRate)
        else {
            cancel()
            return nil
        }
        input.follow(microphone, taken, on: queue) { [weak self] in self?.took($0) }
        engine.prepare()
        guard (try? engine.start()) != nil else {
            cancel()
            return nil
        }
    }

    /// From 0 to 1, of the last piece.
    var level: Float { queue.sync { loud } }

    private func took(_ piece: Data) {
        loud = loudness(piece)
        try? file.add(piece)
    }

    /// The recording, or nothing when nothing was heard.
    func stop() -> URL? {
        engine.inputNode.removeTap(onBus: 0)
        engine.stop()
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
        let kept = queue.sync { (try? file.finish()) == true }
        return kept ? file.url : nil
    }

    func cancel() {
        if let url = stop() { try? FileManager.default.removeItem(at: url) }
    }
}
