// The short sound heard when a bot finishes, made here from the notes of web/src/lib/sounds.svelte.ts.
import Foundation

private let rate = 22_050
/// Seconds of one note.
private let note = 0.09
private let loud = 0.12

private func pitches(_ chime: Chime) -> [Double] {
    switch chime {
    case .bell: [784, 587]
    case .drop: [1047, 523]
    case .ring: [659, 784, 988]
    }
}

/// The sound as a WAV of 16 bits and one channel, which any player takes.
public func chimeWave(_ chime: Chime) -> Data {
    let length = Int(note * Double(rate))
    var samples = Data()
    for pitch in pitches(chime) {
        for at in 0..<length {
            let time = Double(at) / Double(rate)
            // Rises in a hundredth of a second and fades to the end, so that notes do not click.
            let volume = loud * min(1, time / 0.01) * (1 - Double(at) / Double(length))
            let value = Int16(volume * sin(2 * Double.pi * pitch * time) * Double(Int16.max))
            samples.little(value)
        }
    }
    return waveOf(samples, rate: rate)
}

/// Sound of 16 bits and one channel with the header of a WAV in front, which any player takes.
public func waveOf(_ samples: Data, rate: Int) -> Data {
    var wave = Data("RIFF".utf8)
    wave.little(UInt32(36 + samples.count))
    wave.append(contentsOf: "WAVEfmt ".utf8)
    wave.little(UInt32(16))
    wave.little(UInt16(1))
    wave.little(UInt16(1))
    wave.little(UInt32(rate))
    wave.little(UInt32(rate * 2))
    wave.little(UInt16(2))
    wave.little(UInt16(16))
    wave.append(contentsOf: "data".utf8)
    wave.little(UInt32(samples.count))
    wave.append(samples)
    return wave
}

extension Data {
    fileprivate mutating func little(_ value: some FixedWidthInteger) {
        Swift.withUnsafeBytes(of: value.littleEndian) { append(contentsOf: $0) }
    }
}
