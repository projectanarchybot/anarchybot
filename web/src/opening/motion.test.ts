import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { circles } from '../ui/circles'
import { OPENING, reach, scene, STEPS, type Circle } from './motion'

const drawn = circles(readFileSync(new URL('../ui/Logo.svelte', import.meta.url), 'utf8'))

/** The logo in the middle of a screen, as the page puts it: the ring by its outer edge, its line and the balls. */
function logo(width: number, height: number, side: number) {
  const unit = side / 88
  const placed = ({ x, y, r }: Circle): Circle => ({ x: width / 2 + (x - 48) * unit, y: height / 2 + (y - 48) * unit, r: r * unit })
  const empty = drawn.find((one) => one.stroke > 0)!
  const ring = placed({ ...empty, r: empty.r + empty.stroke / 2 })
  const balls = drawn.filter((one) => one !== empty).map(placed)
  return { ring, line: empty.stroke * unit, balls, far: reach(ring, width, height) }
}

/** The scene as it is drawn: from each step to the next, the balls by their angle and distance from the ring. */
function shown(at: ReturnType<typeof logo>, time: number) {
  const step = Math.min(STEPS - 1, Math.floor(time * STEPS))
  const share = time * STEPS - step
  const [before, after] = [step, step + 1].map((one) => scene(at.ring, at.line, at.balls, at.far, one / STEPS))
  const between = (a: number, b: number) => a + (b - a) * share
  return {
    radius: between(before!.radius, after!.radius),
    balls: before!.balls.map((one, i) => {
      const angle = between(one.angle, after!.balls[i]!.angle)
      const distance = between(one.distance, after!.balls[i]!.distance)
      return { x: at.ring.x + Math.cos(angle) * distance, y: at.ring.y + Math.sin(angle) * distance, r: one.r }
    }),
  }
}

const SCREENS = [
  { width: 320, height: 568, side: OPENING.side.narrow },
  { width: 390, height: 844, side: OPENING.side.narrow },
  { width: 844, height: 390, side: OPENING.side.wide },
  { width: 1440, height: 900, side: OPENING.side.wide },
  { width: 3840, height: 2160, side: OPENING.side.wide },
]

describe.each(SCREENS)('the opening on a screen of $width by $height', ({ width, height, side }) => {
  const at = logo(width, height, side)
  const times = Array.from({ length: 721 }, (_, i) => i / 720)

  it('starts as the logo', () => {
    const first = scene(at.ring, at.line, at.balls, at.far, 0)
    expect(first.radius).toBeCloseTo(at.ring.r)
    expect(first.line).toBeCloseTo(at.line)
    first.balls.forEach((ball, i) => {
      expect(ball.x).toBeCloseTo(at.balls[i]!.x)
      expect(ball.y).toBeCloseTo(at.balls[i]!.y)
    })
  })

  it('never lets a ball touch another nor the ring', () => {
    for (const time of times) {
      const { radius, balls } = shown(at, time)
      for (const [i, ball] of balls.entries()) {
        expect(Math.hypot(ball.x - at.ring.x, ball.y - at.ring.y) - radius, `ball ${i} and the ring at ${time}`).toBeGreaterThan(ball.r)
        for (const [j, other] of balls.entries()) {
          if (j > i) expect(Math.hypot(ball.x - other.x, ball.y - other.y), `balls ${i} and ${j} at ${time}`).toBeGreaterThan(ball.r + other.r)
        }
      }
    }
  })

  it('ends with the whole screen inside the ring and every ball out of it', () => {
    const last = scene(at.ring, at.line, at.balls, at.far, 1)
    for (const x of [0, width]) {
      for (const y of [0, height]) expect(Math.hypot(x - at.ring.x, y - at.ring.y)).toBeLessThan(last.radius - last.line)
    }
    for (const ball of last.balls) {
      const outside = ball.x < -ball.r || ball.x > width + ball.r || ball.y < -ball.r || ball.y > height + ball.r
      expect(outside, `a ball at ${ball.x}, ${ball.y}`).toBe(true)
    }
  })

  it('leaves a ball still until the ring reaches it', () => {
    let pushed = 0
    for (const time of times) {
      const { radius, balls } = scene(at.ring, at.line, at.balls, at.far, time)
      balls.forEach((ball, i) => {
        const home = at.balls[i]!
        // Not reached yet: further from the ring than it is ever kept.
        if (Math.hypot(home.x - at.ring.x, home.y - at.ring.y) - radius > home.r * 1.2) {
          expect(Math.hypot(ball.x - home.x, ball.y - home.y)).toBeLessThan(0.001)
        } else pushed++
      })
    }
    expect(pushed).toBeGreaterThan(0)
  })
})
