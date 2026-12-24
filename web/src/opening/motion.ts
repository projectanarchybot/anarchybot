// Where the ring and the balls of the opening are at each instant. No page is touched here.

export type Circle = { x: number; y: number; r: number }

/** What the opening is made of, the same in the web and in the apps, which read it from here. */
export const OPENING = {
  /** The side of the logo, on a narrow screen and on a wide one, as the drawing has it. */
  side: { narrow: 128, wide: 160 },
  /** How long the ring takes from the logo to out of the screen, in milliseconds. */
  duration: 360,
  /** The `cubic-bezier` it grows by. */
  curve: [0.32, 0.72, 0, 1],
  /**
   * The directions the balls are pushed to, in degrees from the ring and clockwise, one for each ball of the logo in
   * the order it is drawn. Each has its own, so that no ball crosses the way of another.
   */
  aims: [208, -28, 149, 90, 31],
  /** How far a ball is kept from the ring that pushes it, in radii of the ring. */
  kept: 0.12,
  /** A ball is at its direction once the radius of the ring grew this much since it was reached, in its logarithm. */
  turned: 0.75,
  /** How much of its thickness the line of the ring loses along the way, and the least it keeps, in pixels. */
  thinning: 0.5,
  thinnest: 3,
  /** How far past the furthest corner the ring goes, in times the way to it. */
  beyond: 1.03,
  /** With less motion asked for, the logo only gives place to the app, in milliseconds. */
  fade: 150,
  /** The longest the app takes before the logo shows that something is going on, in milliseconds. */
  patience: 400,
  /** How long one ball takes to grow and come back, how long after the one at its left it does, and how big it gets. */
  beat: 1000,
  next: 110,
  growth: 1.14,
}

/** How many steps the web cuts the way into: as many as its frames, at 60 a second. */
export const STEPS = 24

/** A `cubic-bezier` of CSS, from time to progress. */
function bezier(x1: number, y1: number, x2: number, y2: number): (time: number) => number {
  const at = (a: number, b: number, t: number) => 3 * (1 - t) ** 2 * t * a + 3 * (1 - t) * t * t * b + t ** 3
  return (time) => {
    if (time <= 0) return 0
    if (time >= 1) return 1
    let [low, high] = [0, 1]
    for (let i = 0; i < 24; i++) {
      const middle = (low + high) / 2
      if (at(x1, x2, middle) < time) low = middle
      else high = middle
    }
    return at(y1, y2, low)
  }
}

const ease = bezier(...(OPENING.curve as [number, number, number, number]))
const clamp = (value: number) => Math.min(1, Math.max(0, value))

/** How far the ring has to grow so that no corner of the screen is left inside it. */
export const reach = (ring: Circle, width: number, height: number): number =>
  Math.hypot(Math.max(ring.x, width - ring.x), Math.max(ring.y, height - ring.y)) * OPENING.beyond

/**
 * The scene `time` of the way through, from 0 to 1: the radius of the ring, how thick its line is and where the centre
 * of each ball is, also as its angle and distance from the centre of the ring. `ring` is the empty ring of the logo by
 * its outer edge, and `line` how thick it is there.
 */
export function scene(ring: Circle, line: number, balls: Circle[], far: number, time: number) {
  // The radius is multiplied, not added: the ring seems to grow the same from beginning to end.
  const radius = ring.r * (far / ring.r) ** ease(time)
  return {
    radius,
    // Thinner as it goes, and never less than it takes to be seen.
    line: Math.max(line * (1 - ((radius - ring.r) / (far - ring.r)) * OPENING.thinning), OPENING.thinnest),
    balls: balls.map((ball, index) => {
      const gap = ring.r * OPENING.kept
      const distance = Math.hypot(ball.x - ring.x, ball.y - ring.y)
      const from = Math.atan2(ball.y - ring.y, ball.x - ring.x)
      // A ball stays still until the ring reaches it.
      const met = Math.max(ring.r, distance - ball.r - gap)
      const turned = clamp(Math.log(radius / met) / OPENING.turned)
      const angle = from + (((OPENING.aims[index] ?? 0) * Math.PI) / 180 - from) * turned * (2 - turned)
      const away = Math.max(distance, radius + ball.r + gap)
      return { x: ring.x + Math.cos(angle) * away, y: ring.y + Math.sin(angle) * away, r: ball.r, angle, distance: away }
    }),
  }
}
