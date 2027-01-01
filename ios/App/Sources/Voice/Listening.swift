// What is being heard: an answer spoken by the server, or a recording of the person. One at a time, read as it
// arrives and never whole in memory.
import AVFAudio
import AnarchyShared
import Foundation
import Observation

/// How far ahead of what sounds the reading goes, in pieces of 50 ms.
private let ahead = 40

@MainActor @Observable
final class Listening {
    /// The message or the file that sounds, or that is paused.
    private(set) var playing: String?
    private(set) var paused = false
    /// What could not be heard.
    private(set) var failed: String?

    @ObservationIgnored private let engine = AVAudioEngine()
    @ObservationIgnored private let node = AVAudioPlayerNode()
    @ObservationIgnored private let format = AVAudioFormat(
        standardFormatWithSampleRate: Double(spokenRate), channels: 1)
    @ObservationIgnored private var reading: Task<Void, Never>?
    @ObservationIgnored private var waiting = 0

    init() {
        engine.attach(node)
        engine.connect(node, to: engine.mainMixerNode, format: format)
    }

    /// Plays what is at `path` of the server, past its first `skip` bytes. The same key again pauses it.
    func play(_ key: String, path: String, skip: Int = 0, session: Session?) {
        if playing == key {
            paused.toggle()
            if paused { node.pause() } else { node.play() }
            return
        }
        stop()
        playing = key
        reading = Task { [weak self] in
            let heard = await self?.read(path, skip: skip, session: session) ?? false
            guard !Task.isCancelled, let self else { return }
            stop()
            if !heard { failed = key }
        }
    }

    func stop() {
        reading?.cancel()
        reading = nil
        node.stop()
        engine.stop()
        waiting = 0
        playing = nil
        paused = false
        failed = nil
    }

    /// For how long it has sounded, in milliseconds.
    func elapsed() -> Int64 {
        guard let last = node.lastRenderTime, let time = node.playerTime(forNodeTime: last) else { return 0 }
        return Int64(Double(time.sampleTime) / time.sampleRate * 1000)
    }

    /// Whether anything came to be heard.
    private func read(_ path: String, skip: Int, session: Session?) async -> Bool {
        let audio = AVAudioSession.sharedInstance()
        try? audio.setCategory(.playback, mode: .spokenAudio)
        guard (try? audio.setActive(true)) != nil, let bytes = await session?.sound(at: path),
            !Task.isCancelled, (try? engine.start()) != nil
        else { return false }
        node.play()
        do {
            let some = try await Self.pieces(of: bytes, past: skip) { [weak self] piece in
                try await self?.schedule(piece)
            }
            while waiting > 0 { try await Task.sleep(for: .milliseconds(100)) }
            return some
        } catch {
            return false
        }
    }

    /// Reads away from the main thread, a byte at a time, and hands over pieces of 50 ms. Whether there was any.
    private nonisolated static func pieces(
        of bytes: URLSession.AsyncBytes, past skip: Int, take: @MainActor (Data) async throws -> Void
    ) async throws -> Bool {
        var piece = Data(capacity: spokenPiece)
        var left = skip
        var some = false
        for try await byte in bytes {
            if left > 0 {
                left -= 1
                continue
            }
            piece.append(byte)
            if piece.count == spokenPiece {
                try await take(piece)
                some = true
                piece.removeAll(keepingCapacity: true)
            }
        }
        if piece.count > 1 {
            try await take(piece)
            some = true
        }
        return some
    }

    private func schedule(_ piece: Data) async throws {
        while waiting >= ahead { try await Task.sleep(for: .milliseconds(100)) }
        try Task.checkCancellation()
        guard let buffer = soundBuffer(piece, format) else { return }
        waiting += 1
        node.scheduleBuffer(buffer, completionCallbackType: .dataPlayedBack) { [weak self] _ in
            Task { @MainActor [weak self] in self?.waiting -= 1 }
        }
    }
}
