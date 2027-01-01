// What the camera of a call shows: looked at once a second and sent only when it changed, as
// web/src/calls/showing.ts. Nothing of it is written anywhere.

/// Between one look and the next.
private let lookMs: Int64 = 1000
/// A point changed this much is not the noise of a camera, and this many of them are a change.
private let changedBy = 24
private let changedPoints = 4
private let quality = 80
private let qualityStep = 15
/// What the server takes of one picture.
public let largestPicture = 400 * 1024

public struct Showing: Sendable {
    private var looked: Int64?
    /// The brightness of the picture sent last.
    private var sent: [UInt8]?

    public init() {}

    /// Whether it is time to look again.
    public mutating func looks(at now: Int64) -> Bool {
        if let looked, now - looked < lookMs { return false }
        looked = now
        return true
    }

    /// Whether the picture seen, by the brightness of its points, is to be sent.
    public mutating func sends(_ seen: [UInt8]) -> Bool {
        if let sent, !changed(sent, seen) { return false }
        sent = seen
        return true
    }

    /// The next look sends, changed or not: the other side may have lost the last one.
    public mutating func forget() {
        sent = nil
    }

    private func changed(_ before: [UInt8], _ now: [UInt8]) -> Bool {
        var points = 0
        for (old, new) in zip(before, now) where abs(Int(old) - Int(new)) > changedBy {
            points += 1
            if points >= changedPoints { return true }
        }
        return false
    }
}

/// The picture as good as fits in what the server takes, made by `encode` from a quality of 0 to 100.
public func fitting<Bytes: Collection>(most: Int = largestPicture, _ encode: (Int) -> Bytes?) -> Bytes? {
    for tried in stride(from: quality, to: 0, by: -qualityStep) {
        if let picture = encode(tried), picture.count <= most { return picture }
    }
    return nil
}
