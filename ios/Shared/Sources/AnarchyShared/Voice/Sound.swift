// What passes of the sound of a call, apart from the device that takes and plays it: the pieces the
// microphone is sent in, how loud a piece is, and which sentence of the bot sounds. Nothing of what
// passes here is written anywhere.
import Foundation

/// What is heard goes at this many samples a second, and what the bot says comes at this many.
public let heardRate = 16_000
public let spokenRate = 24_000

/// 50 ms of what is heard, in bytes of 16-bit samples.
public let heardPiece = heardRate / 10

/// 50 ms of what is said, so that what is cut stops at once.
public let spokenPiece = spokenRate / 10

private let loudest: Float = 32768
private let gain: Float = 4

/// How loud 16-bit samples are, from 0 to 1.
public func loudness(_ piece: Data) -> Float {
    var power: Float = 0
    var count = 0
    piece.withUnsafeBytes { bytes in
        for at in stride(from: 0, to: bytes.count - 1, by: 2) {
            let sample = Int16(littleEndian: bytes.loadUnaligned(fromByteOffset: at, as: Int16.self))
            let one = Float(sample) / loudest
            power += one * one
            count += 1
        }
    }
    return count == 0 ? 0 : min(1, (power / Float(count)).squareRoot() * gain)
}

/// Gathers what comes in any size into pieces of one size.
public struct Pieces: Sendable {
    private let size: Int
    private var held = Data()

    public init(of size: Int) {
        self.size = size
    }

    /// The whole pieces there are with this added.
    public mutating func add(_ more: Data) -> [Data] {
        held.append(more)
        var whole: [Data] = []
        while held.count >= size {
            whole.append(Data(held.prefix(size)))
            held = Data(held.dropFirst(size))
        }
        return whole
    }
}

/// What a bot says as it plays: which sentence sounds, and when all of it did.
public struct Playing: Sendable {
    /// The sentence that began to sound, or whose sound has all played.
    public struct News: Sendable, Equatable {
        public var sentence: Int
        public var done: Bool
    }

    private var next = 0
    private var began = 0
    private var queued: [(sentence: Int, level: Float)] = []
    /// What the speaker holds of before a cut is not counted.
    public private(set) var cut = 0

    public init() {}

    /// What comes from now on is of this sentence.
    public mutating func mark(_ sentence: Int) {
        next = sentence
    }

    /// A piece was handed to the speaker.
    public mutating func take(_ level: Float) -> News? {
        queued.append((next, level))
        return queued.count == 1 ? begins() : nil
    }

    /// The speaker played the oldest piece it was handed after the cut of this number.
    public mutating func played(after cut: Int) -> News? {
        guard cut == self.cut, !queued.isEmpty else { return nil }
        queued.removeFirst()
        if queued.isEmpty { return began == 0 ? nil : News(sentence: began, done: true) }
        return begins()
    }

    /// Drops what waits to be played, which is of an answer that was cut.
    public mutating func hush() {
        cut += 1
        queued.removeAll()
    }

    /// How loud what sounds is.
    public var level: Float { queued.first?.level ?? 0 }

    private mutating func begins() -> News? {
        guard let sentence = queued.first?.sentence, sentence != began, sentence != 0 else { return nil }
        began = sentence
        return News(sentence: sentence, done: false)
    }
}
