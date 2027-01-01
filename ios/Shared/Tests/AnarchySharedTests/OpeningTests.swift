// The way of the balls of the opening, on screens of several shapes. The same cases as on Android
// (OpeningTest.kt).
import Foundation
import Testing

@testable import AnarchyShared

private let steps = 720

/// Width and height in points.
private let screens: [(width: Double, height: Double)] = [(360, 640), (393, 852), (852, 393), (800, 1280)]

private func apart(_ a: Round, _ b: Round) -> Double { hypot(a.x - b.x, a.y - b.y) }

private func eachScreen(_ check: (PlacedMark, Double, Double) -> Void) {
    for screen in screens {
        check(placedMark(screen.width, screen.height), screen.width, screen.height)
    }
}

@Test func theOpeningStartsAsTheLogo() {
    eachScreen { mark, width, height in
        let first = mark.scene(reach(mark.ring, width, height), 0)
        #expect(abs(mark.ring.r - first.radius) < 0.01)
        #expect(abs(mark.line - first.line) < 0.01)
        for (home, ball) in zip(mark.balls, first.balls) { #expect(apart(home, ball) < 0.01) }
    }
}

@Test func noBallTouchesAnotherNorTheRing() {
    eachScreen { mark, width, height in
        let far = reach(mark.ring, width, height)
        var touched: [Int] = []
        for step in 0...steps {
            let now = mark.scene(far, Double(step) / Double(steps))
            for (at, ball) in now.balls.enumerated() {
                let others = now.balls.dropFirst(at + 1)
                if apart(ball, mark.ring) - now.radius <= ball.r
                    || others.contains(where: { apart(ball, $0) <= ball.r + $0.r })
                {
                    touched.append(step)
                }
            }
        }
        #expect(touched.isEmpty)
    }
}

@Test func itEndsWithTheScreenInsideTheRingAndEveryBallOut() {
    eachScreen { mark, width, height in
        let last = mark.scene(reach(mark.ring, width, height), 1)
        for x in [0, width] {
            for y in [0, height] {
                #expect(apart(Round(x: x, y: y, r: 0), mark.ring) < last.radius - last.line)
            }
        }
        for ball in last.balls {
            #expect(ball.x < -ball.r || ball.x > width + ball.r || ball.y < -ball.r || ball.y > height + ball.r)
        }
    }
}

@Test func aBallIsStillUntilTheRingReachesIt() {
    eachScreen { mark, width, height in
        let far = reach(mark.ring, width, height)
        var pushed = 0
        var early = 0
        for step in 0...steps {
            let now = mark.scene(far, Double(step) / Double(steps))
            for (home, ball) in zip(mark.balls, now.balls) {
                // Not reached yet: further from the ring than it is ever kept.
                if apart(home, mark.ring) - now.radius > home.r * 1.2 {
                    if apart(home, ball) >= 0.01 { early += 1 }
                } else {
                    pushed += 1
                }
            }
        }
        #expect(early == 0)
        #expect(pushed > 0)
    }
}

@Test func theBallsGrowOneAfterAnotherOnlyOnceTheAppTakesLong() {
    let first = OpeningValues.patience
    let peak = first + OpeningValues.beat * 0.18
    #expect(beat(0, turn: 0) == 1)
    #expect(beat(first, turn: 0) == 1)
    #expect(abs(beat(peak, turn: 0) - OpeningValues.growth) < 0.001)
    #expect(beat(peak, turn: 1) < OpeningValues.growth)
    #expect(beat(first + OpeningValues.beat / 2, turn: 0) == 1)
}
