// What the microphone hears, written to a file as the WAV the server takes: one channel, 16 bits. It is never
// whole in memory.
import Foundation

public let waveHeader = 44

private func little<Number: FixedWidthInteger>(_ number: Number) -> Data {
    withUnsafeBytes(of: number.littleEndian) { Data($0) }
}

private func header(samples: Int) -> Data {
    var whole = Data("RIFF".utf8)
    whole += little(UInt32(waveHeader - 8 + samples))
    whole += Data("WAVEfmt ".utf8)
    // Samples as they are, one channel.
    whole += little(UInt32(16)) + little(UInt16(1)) + little(UInt16(1))
    whole += little(UInt32(heardRate)) + little(UInt32(heardRate * 2)) + little(UInt16(2)) + little(UInt16(16))
    whole += Data("data".utf8)
    whole += little(UInt32(samples))
    return whole
}

/// Used by one task at a time.
public final class WaveFile {
    public let url: URL
    private let handle: FileHandle
    private var samples = 0

    public init(_ url: URL) throws {
        self.url = url
        try header(samples: 0).write(to: url)
        handle = try FileHandle(forWritingTo: url)
        try handle.seekToEnd()
    }

    public func add(_ piece: Data) throws {
        try handle.write(contentsOf: piece)
        samples += piece.count
    }

    /// Whether there is a recording: one that heard nothing is taken away.
    public func finish() throws -> Bool {
        if samples > 0 {
            try handle.seek(toOffset: 0)
            try handle.write(contentsOf: header(samples: samples))
        }
        try handle.close()
        if samples == 0 { try FileManager.default.removeItem(at: url) }
        return samples > 0
    }
}
