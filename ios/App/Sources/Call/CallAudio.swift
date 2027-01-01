// The microphone and the speaker of one call, with the cancelling of echo of the system. All of it happens
// on a queue of its own, and nothing of what passes here is written anywhere.
import AVFAudio
import AnarchyShared
import Foundation

/// What the microphone gives at once, in frames of its own rate.
private let tapped: AVAudioFrameCount = 2048

final class CallAudio: NSObject, Sounding, @unchecked Sendable {
    private let queue = DispatchQueue(label: "anarchy.call", qos: .userInteractive)
    private let engine = AVAudioEngine()
    private let player = AVAudioPlayerNode()
    private let format = AVAudioFormat(standardFormatWithSampleRate: Double(spokenRate), channels: 1)
    private var playing = Playing()
    private var running = false
    private var muted = false
    private var held = false
    private var mic: Float = 0
    private let heard: @Sendable (Data) -> Void
    /// How loud a piece of the muted microphone was.
    private let silenced: @Sendable (Float) -> Void
    private let told: @Sendable (Playing.News) -> Void

    init(
        heard: @escaping @Sendable (Data) -> Void, silenced: @escaping @Sendable (Float) -> Void,
        told: @escaping @Sendable (Playing.News) -> Void
    ) {
        self.heard = heard
        self.silenced = silenced
        self.told = told
        super.init()
        engine.attach(player)
        engine.connect(player, to: engine.mainMixerNode, format: format)
        // Headphones put in or taken out stop the engine.
        NotificationCenter.default.addObserver(
            self, selector: #selector(changed), name: .AVAudioEngineConfigurationChange, object: engine)
    }

    @objc private func changed() {
        queue.async { self.again() }
    }

    /// How loud the bot, or the microphone, is now, from 0 to 1.
    func level(speaking: Bool) -> Float {
        queue.sync { speaking ? playing.level : muted ? 0 : mic }
    }

    func mute(_ on: Bool) {
        queue.async { self.muted = on }
    }

    /// The system set the call aside, or gave it back: what the bot says waits meanwhile.
    func hold(_ on: Bool) {
        queue.async {
            self.held = on
            guard self.running else { return }
            if on { self.player.pause() } else { self.player.play() }
        }
    }

    /// Once the system gave the sound to the call.
    func start() {
        queue.async { self.run() }
    }

    /// Nothing is heard after this.
    func stop() {
        queue.async { self.halt() }
    }

    func mark(_ sentence: Int) {
        queue.async { self.playing.mark(sentence) }
    }

    func play(_ samples: Data) {
        queue.async {
            guard let buffer = soundBuffer(samples, self.format) else { return }
            let news = self.playing.take(loudness(samples))
            let cut = self.playing.cut
            self.player.scheduleBuffer(buffer, completionCallbackType: .dataPlayedBack) { [weak self] _ in
                guard let self else { return }
                self.queue.async { self.played(after: cut) }
            }
            if let news { self.told(news) }
        }
    }

    /// Drops what waits to be played, which is of an answer that was cut.
    func hush() {
        queue.async {
            self.playing.hush()
            self.player.stop()
            if self.running && !self.held { self.player.play() }
        }
    }

    private func played(after cut: Int) {
        if let news = playing.played(after: cut) { told(news) }
    }

    private func run() {
        guard !running else { return }
        let input = engine.inputNode
        try? input.setVoiceProcessingEnabled(true)
        let taken = input.outputFormat(forBus: 0)
        // A machine without a microphone, as a simulator may be, gives a format of nothing, and a tap on it
        // ends the app.
        guard taken.sampleRate > 0, taken.channelCount > 0, let microphone = Microphone(rate: taken.sampleRate)
        else { return }
        input.follow(microphone, taken, on: queue) { [weak self] in self?.took($0) }
        engine.prepare()
        do {
            try engine.start()
        } catch {
            input.removeTap(onBus: 0)
            return
        }
        running = true
        if !held { player.play() }
    }

    private func halt() {
        guard running else { return }
        running = false
        engine.inputNode.removeTap(onBus: 0)
        player.stop()
        engine.stop()
    }

    private func again() {
        guard running else { return }
        halt()
        run()
    }

    private func took(_ piece: Data) {
        guard running, !held else { return }
        let level = loudness(piece)
        mic = level
        if muted { silenced(level) } else { heard(piece) }
    }
}

/// What a bot says, as it comes, made ready to be played.
func soundBuffer(_ samples: Data, _ format: AVAudioFormat?) -> AVAudioPCMBuffer? {
    let count = samples.count / 2
    guard let format, let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(count)),
        let out = buffer.floatChannelData?[0]
    else { return nil }
    buffer.frameLength = AVAudioFrameCount(count)
    samples.withUnsafeBytes { bytes in
        for at in 0..<count {
            let sample = Int16(littleEndian: bytes.loadUnaligned(fromByteOffset: at * 2, as: Int16.self))
            out[at] = Float(sample) / 32768
        }
    }
    return buffer
}

extension AVAudioInputNode {
    /// Hands `took`, on `queue`, the pieces of what is heard.
    func follow(
        _ microphone: Microphone, _ format: AVAudioFormat, on queue: DispatchQueue,
        took: @escaping @Sendable (Data) -> Void
    ) {
        installTap(onBus: 0, bufferSize: tapped, format: format) { buffer, _ in
            let pieces = microphone.take(buffer)
            queue.async { for piece in pieces { took(piece) } }
        }
    }
}

/// Turns what the microphone of the device gives into the pieces the server hears. Only the tap uses it.
final class Microphone: @unchecked Sendable {
    private let converter: AVAudioConverter
    private let mono: AVAudioFormat
    private let wanted: AVAudioFormat
    private var next: AVAudioPCMBuffer?
    private var pieces = Pieces(of: heardPiece)

    init?(rate: Double) {
        guard let mono = AVAudioFormat(standardFormatWithSampleRate: rate, channels: 1),
            let wanted = AVAudioFormat(
                commonFormat: .pcmFormatInt16, sampleRate: Double(heardRate), channels: 1, interleaved: true),
            let converter = AVAudioConverter(from: mono, to: wanted)
        else { return nil }
        self.mono = mono
        self.wanted = wanted
        self.converter = converter
    }

    func take(_ buffer: AVAudioPCMBuffer) -> [Data] {
        // The first channel: with the echo cancelled a device may give several.
        guard let from = buffer.floatChannelData?[0],
            let one = AVAudioPCMBuffer(pcmFormat: mono, frameCapacity: buffer.frameLength),
            let into = one.floatChannelData?[0]
        else { return [] }
        into.update(from: from, count: Int(buffer.frameLength))
        one.frameLength = buffer.frameLength
        let room = AVAudioFrameCount(Double(buffer.frameLength) * wanted.sampleRate / mono.sampleRate) + 16
        guard let out = AVAudioPCMBuffer(pcmFormat: wanted, frameCapacity: room) else { return [] }
        next = one
        var failed: NSError?
        converter.convert(to: out, error: &failed) { [unowned self] _, status in
            let given = next
            next = nil
            status.pointee = given == nil ? .noDataNow : .haveData
            return given
        }
        guard failed == nil, let samples = out.int16ChannelData?[0] else { return [] }
        return pieces.add(Data(bytes: samples, count: Int(out.frameLength) * 2))
    }
}
