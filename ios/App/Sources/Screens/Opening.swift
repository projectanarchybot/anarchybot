// The opening of the app, as web/src/opening has it: the logo stays in the middle and, once the first screen
// has what it shows, its empty ring grows out of the screen, with the app inside at its real size and place.
// It takes no touch: what is under it answers while it plays.
import AnarchyShared
import SwiftUI

struct Opening: View {
    @Environment(\.accessibilityReduceMotion) private var still
    /// Whether there is something to show under it.
    let ready: Bool
    let done: () -> Void
    @State private var shown = Date()
    /// When the ring began to grow.
    @State private var left: Date?
    @State private var faded = false

    var body: some View {
        TimelineView(.animation(paused: still)) { clock in
            Canvas { context, size in
                draw(&context, size, at: clock.date)
            }
        }
        .ignoresSafeArea()
        .opacity(faded ? 0 : 1)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
        .task(id: ready) {
            guard ready else { return }
            // The first screen is drawn under the logo before anything moves, or the way would start with a jump.
            try? await Task.sleep(for: .milliseconds(30))
            if still {
                withAnimation(.linear(duration: OpeningValues.fade / 1000)) { faded = true }
            } else {
                left = Date()
            }
            let length = still ? OpeningValues.fade : OpeningValues.duration
            try? await Task.sleep(for: .milliseconds(Int(length)))
            done()
        }
    }

    private func draw(_ context: inout GraphicsContext, _ size: CGSize, at date: Date) {
        let mark = placedMark(size.width, size.height)
        let far = reach(mark.ring, size.width, size.height)
        let time = left.map { min(1, max(0, date.timeIntervalSince($0) * 1000 / OpeningValues.duration)) } ?? 0
        let scene = mark.scene(far, time)
        let middle = CGPoint(x: mark.ring.x, y: mark.ring.y)
        let circle = { (center: CGPoint, radius: Double) in
            Path(ellipseIn: CGRect(x: center.x - radius, y: center.y - radius, width: 2 * radius, height: 2 * radius))
        }
        // What is outside the ring is a circle with a line as wide as what is left to the corners.
        let outside = far - scene.radius
        if left == nil {
            context.fill(Path(CGRect(origin: .zero, size: size)), with: .color(Tint.window))
        } else if outside > 0 {
            context.stroke(circle(middle, scene.radius + outside / 2), with: .color(Tint.window), lineWidth: outside)
        }
        context.stroke(circle(middle, scene.radius - scene.line / 2), with: .color(Tint.ink), lineWidth: scene.line)
        // One that was growing goes back to its size as it leaves.
        let growing = still ? 0 : max(0, 1 - 4 * time)
        let order = mark.balls.map(\.x).sorted()
        let elapsed = (left ?? date).timeIntervalSince(shown) * 1000
        for (at, ball) in scene.balls.enumerated() {
            let turn = order.firstIndex(of: mark.balls[at].x) ?? 0
            let scale = 1 + (beat(elapsed, turn: turn) - 1) * growing
            let center = CGPoint(x: ball.x, y: ball.y)
            context.fill(circle(center, ball.r * scale), with: .color(tone(mark.colors[at])))
        }
    }
}
