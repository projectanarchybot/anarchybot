// Where the ring and the balls of the opening are at each instant, as web/src/opening/motion.ts works it
// out. Lengths are in points, times in milliseconds.
import Foundation

/// The square the logo is drawn in, and the edge left around it (web/src/ui/Logo.svelte).
public let markGrid = 88.0
public let markEdge = 4.0

public struct Round: Sendable, Equatable {
    public let x: Double
    public let y: Double
    public let r: Double
}

/// The mark in the middle of a screen: the empty ring by its outer edge, how thick it is, and the balls.
public struct PlacedMark: Sendable {
    public let ring: Round
    public let line: Double
    public let balls: [Round]
    public let colors: [String]
}

/// The radius of the ring, how thick its line is and where each ball is.
public struct OpeningScene: Sendable {
    public let radius: Double
    public let line: Double
    public let balls: [Round]
}

public func placedMark(_ width: Double, _ height: Double) -> PlacedMark {
    let unit = OpeningValues.side / markGrid
    let middle = markEdge + markGrid / 2
    let placed = { (dot: MarkDot, radius: Double) in
        Round(x: width / 2 + (dot.x - middle) * unit, y: height / 2 + (dot.y - middle) * unit, r: radius * unit)
    }
    let empty = markDots.first { $0.stroke > 0 } ?? markDots[0]
    let full = markDots.filter { $0.stroke <= 0 }
    return PlacedMark(
        ring: placed(empty, empty.radius + empty.stroke / 2), line: empty.stroke * unit,
        balls: full.map { placed($0, $0.radius) }, colors: full.map(\.color))
}

/// How far the ring has to grow so that no corner of the screen is left inside it.
public func reach(_ ring: Round, _ width: Double, _ height: Double) -> Double {
    hypot(max(ring.x, width - ring.x), max(ring.y, height - ring.y)) * OpeningValues.beyond
}

extension PlacedMark {
    /// The scene `time` of the way through, from 0 to 1, with the ring going as far as `far`.
    public func scene(_ far: Double, _ time: Double) -> OpeningScene {
        // The radius is multiplied, not added: the ring seems to grow the same from beginning to end.
        let curve = OpeningValues.curve
        let radius = ring.r * pow(far / ring.r, eased(time, curve[0], curve[1], curve[2], curve[3]))
        let thinned = line * (1 - (radius - ring.r) / (far - ring.r) * OpeningValues.thinning)
        return OpeningScene(
            radius: radius, line: max(thinned, OpeningValues.thinnest),
            balls: balls.enumerated().map { index, ball in
                let gap = ring.r * OpeningValues.kept
                let distance = hypot(ball.x - ring.x, ball.y - ring.y)
                let from = atan2(ball.y - ring.y, ball.x - ring.x)
                // A ball stays still until the ring reaches it.
                let met = max(ring.r, distance - ball.r - gap)
                let turned = min(1, max(0, log(radius / met) / OpeningValues.turned))
                let aim = OpeningValues.aims[index] * .pi / 180
                let angle = from + (aim - from) * turned * (2 - turned)
                let away = max(distance, radius + ball.r + gap)
                return Round(x: ring.x + cos(angle) * away, y: ring.y + sin(angle) * away, r: ball.r)
            })
    }
}

/// A `cubic-bezier` of CSS, from time to progress.
private func eased(_ time: Double, _ x1: Double, _ y1: Double, _ x2: Double, _ y2: Double) -> Double {
    if time <= 0 { return 0 }
    if time >= 1 { return 1 }
    let at = { (a: Double, b: Double, t: Double) in
        3 * (1 - t) * (1 - t) * t * a + 3 * (1 - t) * t * t * b + t * t * t
    }
    var low = 0.0
    var high = 1.0
    for _ in 0..<24 {
        let middle = (low + high) / 2
        if at(x1, x2, middle) < time { low = middle } else { high = middle }
    }
    return at(y1, y2, low)
}

/// How big a ball is `elapsed` milliseconds after the logo showed, while the app takes long: one after the
/// other, by its `turn` from the left.
public func beat(_ elapsed: Double, turn: Int) -> Double {
    let since = elapsed - OpeningValues.patience - Double(turn) * OpeningValues.next
    guard since > 0 else { return 1 }
    // Up in the first 18 hundredths of a beat, down in as many, and still for the rest.
    let half = 0.18
    let phase = since.truncatingRemainder(dividingBy: OpeningValues.beat) / OpeningValues.beat
    guard phase < 2 * half else { return 1 }
    let part = phase < half ? phase / half : 2 - phase / half
    return 1 + (OpeningValues.growth - 1) * eased(part, 0.42, 0, 0.58, 1)
}
