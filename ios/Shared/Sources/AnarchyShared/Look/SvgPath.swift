// The drawings of the web are SVG paths: read here into the few strokes any system draws.
import Foundation

public struct Point: Sendable, Equatable {
    public var x: Double
    public var y: Double

    public init(_ x: Double, _ y: Double) {
        self.x = x
        self.y = y
    }
}

public enum Stroke: Sendable, Equatable {
    case move(Point)
    case line(Point)
    case curve(Point, Point, to: Point)
    case quad(Point, to: Point)
    case close
}

/// Nothing when the path says something that is not understood.
public func strokes(of path: String) -> [Stroke]? {
    var reader = Reader(path)
    var found: [Stroke] = []
    var at = Point(0, 0)
    var start = at
    var command: Character?
    while !reader.ended {
        if let letter = reader.letter() {
            command = letter
        }
        guard let letter = command, let kind = letter.uppercased().first else { return nil }
        let base = letter.isLowercase ? at : Point(0, 0)
        func point() -> Point? {
            guard let x = reader.number(), let y = reader.number() else { return nil }
            return Point(base.x + x, base.y + y)
        }
        switch kind {
        case "M":
            guard let to = point() else { return nil }
            found.append(.move(to))
            at = to
            start = to
            // What follows without a letter are lines.
            command = letter.isLowercase ? "l" : "L"
        case "L":
            guard let to = point() else { return nil }
            found.append(.line(to))
            at = to
        case "H":
            guard let x = reader.number() else { return nil }
            at = Point(base.x + x, at.y)
            found.append(.line(at))
        case "V":
            guard let y = reader.number() else { return nil }
            at = Point(at.x, base.y + y)
            found.append(.line(at))
        case "C":
            guard let first = point(), let second = point(), let to = point() else { return nil }
            found.append(.curve(first, second, to: to))
            at = to
        case "Q":
            guard let control = point(), let to = point() else { return nil }
            found.append(.quad(control, to: to))
            at = to
        case "A":
            guard let rx = reader.number(), let ry = reader.number(), let turn = reader.number(),
                let large = reader.flag(), let sweep = reader.flag(), let to = point()
            else { return nil }
            found += arc(from: at, to: to, radii: Point(rx, ry), turn: turn, large: large, sweep: sweep)
            at = to
        case "Z":
            found.append(.close)
            at = start
            command = nil
        default:
            return nil
        }
    }
    return found
}

private struct Reader {
    private let text: [Character]
    private var at = 0

    init(_ path: String) {
        text = Array(path)
    }

    private mutating func skip() {
        while at < text.count && (text[at] == " " || text[at] == "," || text[at].isNewline) {
            at += 1
        }
    }

    var ended: Bool {
        var next = self
        next.skip()
        return next.at == next.text.count
    }

    mutating func letter() -> Character? {
        skip()
        guard at < text.count, text[at].isLetter else { return nil }
        defer { at += 1 }
        return text[at]
    }

    /// The flags of an arc may be written stuck to what follows.
    mutating func flag() -> Bool? {
        skip()
        guard at < text.count, text[at] == "0" || text[at] == "1" else { return nil }
        defer { at += 1 }
        return text[at] == "1"
    }

    mutating func number() -> Double? {
        skip()
        let from = at
        var dotted = false
        if at < text.count && (text[at] == "-" || text[at] == "+") { at += 1 }
        while at < text.count {
            if text[at] == "." && !dotted {
                dotted = true
            } else if !text[at].isNumber {
                break
            }
            at += 1
        }
        return Double(String(text[from..<at]))
    }
}

/// An arc of an ellipse as curves, by the arithmetic of the SVG specification.
private func arc(from: Point, to: Point, radii: Point, turn: Double, large: Bool, sweep: Bool) -> [Stroke] {
    var rx = abs(radii.x)
    var ry = abs(radii.y)
    guard rx > 0, ry > 0, from != to else { return [.line(to)] }
    let phi = turn * .pi / 180
    let (cosine, sine) = (cos(phi), sin(phi))
    let halfX = (from.x - to.x) / 2
    let halfY = (from.y - to.y) / 2
    let x = cosine * halfX + sine * halfY
    let y = cosine * halfY - sine * halfX
    // Radii too short to reach are made just long enough.
    let short = (x * x) / (rx * rx) + (y * y) / (ry * ry)
    if short > 1 {
        rx *= short.squareRoot()
        ry *= short.squareRoot()
    }
    let under = rx * rx * y * y + ry * ry * x * x
    let factor = (large == sweep ? -1 : 1) * max(0, (rx * rx * ry * ry - under) / under).squareRoot()
    let cx = factor * rx * y / ry
    let cy = -factor * ry * x / rx
    let centre = Point(cosine * cx - sine * cy + (from.x + to.x) / 2, sine * cx + cosine * cy + (from.y + to.y) / 2)
    let begin = atan2((y - cy) / ry, (x - cx) / rx)
    var span = atan2((-y - cy) / ry, (-x - cx) / rx) - begin
    if sweep && span < 0 { span += 2 * .pi }
    if !sweep && span > 0 { span -= 2 * .pi }
    let pieces = max(1, Int((abs(span) / (.pi / 2)).rounded(.up)))
    let step = span / Double(pieces)
    let reach = 4.0 / 3.0 * tan(step / 4)
    func on(_ px: Double, _ py: Double) -> Point {
        Point(centre.x + rx * px * cosine - ry * py * sine, centre.y + rx * px * sine + ry * py * cosine)
    }
    return (0..<pieces).map { piece in
        let a = begin + step * Double(piece)
        let b = a + step
        return .curve(
            on(cos(a) - reach * sin(a), sin(a) + reach * cos(a)),
            on(cos(b) + reach * sin(b), sin(b) - reach * cos(b)),
            to: piece == pieces - 1 ? to : on(cos(b), sin(b)))
    }
}
