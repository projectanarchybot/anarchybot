// The faces of the bots, the icons, the mark and the visor, drawn as the web draws them.
import AnarchyShared
import SwiftUI

private let grid = 40.0
private let signWidth = 4.4

/// Each drawing is read once, however many times it is on screen.
@MainActor private var parsed: [String: Path] = [:]

@MainActor
private func path(_ data: String) -> Path {
    if let known = parsed[data] { return known }
    let made = traced(data)
    parsed[data] = made
    return made
}

/// A drawing of the web as a path of the system.
func traced(_ data: String) -> Path {
    var made = Path()
    for one in strokes(of: data) ?? [] {
        switch one {
        case .move(let to): made.move(to: CGPoint(to))
        case .line(let to): made.addLine(to: CGPoint(to))
        case .curve(let first, let second, let to):
            made.addCurve(to: CGPoint(to), control1: CGPoint(first), control2: CGPoint(second))
        case .quad(let control, let to): made.addQuadCurve(to: CGPoint(to), control: CGPoint(control))
        case .close: made.closeSubpath()
        }
    }
    return made
}

extension CGPoint {
    fileprivate init(_ point: Point) {
        self.init(x: point.x, y: point.y)
    }
}

/// A path of the grid of the drawings, at whatever size it is shown.
private struct Drawn: Shape {
    let path: Path

    func path(in rect: CGRect) -> Path {
        path.applying(CGAffineTransform(scaleX: rect.width / grid, y: rect.height / grid))
    }
}

/// Without a colour of its own it is drawn in `ink`, and the piece shows what is behind.
struct Icon: View {
    let art: Art
    var ink = Tint.ink
    var size = 18.0
    var lit = false

    var body: some View {
        ZStack {
            if let sign = art.sign {
                Drawn(path: path(sign))
                    .stroke(
                        ink, style: StrokeStyle(lineWidth: signWidth * size / grid, lineCap: .round, lineJoin: .round))
            } else {
                Drawn(path: path(art.parts)).fill(ink)
                if lit {
                    Drawn(path: path(art.body)).fill(ink)
                    Drawn(path: path(art.piece)).fill(darkPiece)
                    Drawn(path: path(art.mark)).fill(.white)
                } else {
                    Drawn(path: path(art.body)).fill(ink, style: FillStyle(eoFill: true))
                }
            }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

private let blinkEvery = Duration.milliseconds(5640)
private let blinkHalf = 0.18
private let reading = 2.4

/// A bot, in a square of `size`. `state` is what its eyes say; without one it only looks.
struct BotFace: View {
    let shape: String
    let tone: Color
    var size = 36.0
    var state: BotState?
    /// Its eyes say the state without moving, as on a picture.
    var still = false

    var body: some View {
        ZStack {
            BotBody(shape: shape, tone: tone, size: size)
            RoundedRectangle(cornerRadius: 7.2 * size / grid)
                .fill(darkPiece)
                .frame(width: 26.4 * size / grid, height: 14.4 * size / grid)
                .position(x: (6.8 + 13.2) * size / grid, y: (12 + 7.2) * size / grid)
            if let eyes = botEyes[state?.rawValue ?? "listening"] ?? botEyes["listening"] {
                Look(eyes: eyes, size: size, state: state, still: still)
            }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

/// The shape of a bot alone, without its face.
struct BotBody: View {
    let shape: String
    let tone: Color
    let size: Double

    var body: some View {
        Drawn(path: path(botBodies[shape] ?? botBodies["petals"] ?? ""))
            .fill(tone)
            .frame(width: size, height: size)
            .accessibilityHidden(true)
    }
}

/// The eyes, which blink, or follow a line while working.
private struct Look: View {
    @Environment(\.accessibilityReduceMotion) private var reduced
    let eyes: Eyes
    let size: Double
    let state: BotState?
    let still: Bool
    @State private var lid = 1.0
    @State private var across = false

    var body: some View {
        let drawn = path(eyes.path)
        let centre = drawn.boundingRect
        // Fine lines are never thinner than a pixel and a half on screen.
        let width = eyes.least ? max(eyes.width, 60 / size) : eyes.width
        ZStack {
            if width > 0 {
                Drawn(path: drawn)
                    .stroke(Color(hex: eyes.color), style: StrokeStyle(lineWidth: width * size / grid, lineCap: .round))
            } else {
                Drawn(path: drawn).fill(Color(hex: eyes.color))
            }
        }
        .scaleEffect(x: 1, y: lid, anchor: UnitPoint(x: centre.midX / grid, y: centre.midY / grid))
        .offset(x: state == .working && !(still || reduced) ? (across ? 1.5 : -1.5) * size / grid : 0)
        .task(id: state) { await move() }
    }

    private func move() async {
        lid = 1
        across = false
        guard let state, state != .resting, !still, !reduced else { return }
        if state == .working {
            withAnimation(.easeInOut(duration: reading).repeatForever(autoreverses: true)) { across = true }
            return
        }
        while (try? await Task.sleep(for: blinkEvery)) != nil {
            withAnimation(.linear(duration: blinkHalf)) { lid = 0.12 }
            guard (try? await Task.sleep(for: .seconds(blinkHalf))) != nil else { return }
            withAnimation(.linear(duration: blinkHalf)) { lid = 1 }
        }
    }
}

/// Five that work together, and nobody at the top.
struct Mark: View {
    var size = 52.0
    var ink = Tint.ink

    var body: some View {
        let unit = size / markGrid
        ZStack {
            ForEach(markDots.indices, id: \.self) { at in
                let dot = markDots[at]
                Group {
                    if dot.stroke > 0 {
                        Circle().stroke(ink, lineWidth: dot.stroke * unit)
                    } else {
                        Circle().fill(tone(dot.color))
                    }
                }
                .frame(width: 2 * dot.radius * unit, height: 2 * dot.radius * unit)
                .position(x: (dot.x - markEdge) * unit, y: (dot.y - markEdge) * unit)
            }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

private let wave = 1.4
/// Each dot a fifth of a turn after the one before.
private let lag = [0, 0.2, 0.4]

/// How a dot is at this part of the wave: how much light and how high, as ui/Dots.svelte.
private func wavePoint(_ part: Double) -> (light: Double, rise: Double) {
    let folded = part > 0.5 ? 1 - part : part
    let steps = [(0.0, 1.0, -0.76), (0.167, 0.7, -0.38), (0.25, 0.4, 0.0)]
    guard folded < 0.25 else { return (0.4, 0) }
    let next = steps.firstIndex { $0.0 > folded } ?? 2
    let (from, to) = (steps[next - 1], steps[next])
    let along = (folded - from.0) / (to.0 - from.0)
    return (from.1 + (to.1 - from.1) * along, from.2 + (to.2 - from.2) * along)
}

/// Three dots that rise and light one after the other: the sign of an answer on its way.
struct Dots: View {
    @Environment(\.accessibilityReduceMotion) var still
    let size: Double

    var body: some View {
        TimelineView(.animation(paused: still)) { time in
            HStack(spacing: size) {
                ForEach(0..<3, id: \.self) { at in
                    let part = (time.date.timeIntervalSinceReferenceDate / wave + 1 - lag[at]).truncatingRemainder(
                        dividingBy: 1)
                    let now: (light: Double, rise: Double) =
                        still ? ([1, 0.7, 0.4][at], at == 0 ? -0.57 : 0) : wavePoint(part)
                    Circle()
                        .frame(width: size, height: size)
                        .opacity(now.light)
                        .offset(y: now.rise * size)
                }
            }
        }
        .accessibilityHidden(true)
    }
}

/// The black of the faces in both themes, with the thin edge of the pill of who works. `small`: beside a
/// sentence that says what is being done.
struct Visor: View {
    var small = false

    var body: some View {
        Dots(size: small ? 4.6 : 6.7)
            .foregroundStyle(.white)
            .frame(width: small ? 44 : 64, height: small ? 22 : 32)
            .background(darkPiece, in: Capsule())
            .overlay(Capsule().strokeBorder(Tint.pillLine))
            .accessibilityHidden(true)
    }
}
