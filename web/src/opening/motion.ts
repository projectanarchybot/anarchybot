// Where the ring and the balls of the opening are at each instant. No page is touched here.

export type Circle = { x: number; y: number; r: number }

/** How long the ring takes from the logo to out of the screen, in milliseconds. */
export const DURATION = 360
/**
 * The directions the balls are pushed to, in degrees from the ring and clockwise, one for each ball of the logo in the
 * order it is drawn. Each has its own, so that no ball crosses the way of another.
 */
const AIMS = [208, -28, 149, 90, 31]
/** How far a ball is kept from the ring that pushes it, in radii of the ring. */
const KEPT = 0.12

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

const ease = bezier(0.32, 0.72, 0, 1)
const clamp = (value: number) => Math.min(1, Math.max(0, value))

/** How far the ring has to grow so that no corner of the screen is left inside it. */
export const reach = (ring: Circle, width: number, height: number): number =>
  Math.hypot(Math.max(ring.x, width - ring.x), Math.max(ring.y, height - ring.y)) * 1.03

/**
 * The scene `time` of the way through, from 0 to 1: the radius of the ring, how thick its line is and where the centre
 * of each ball is. `ring` is the empty ring of the logo by its outer edge, and `line` how thick it is there.
 */
export function scene(ring: Circle, line: number, balls: Circle[], far: number, time: number) {
  // The radius is multiplied, not added: the ring seems to grow the same from beginning to end.
  const radius = ring.r * (far / ring.r) ** ease(time)
  return {
    radius,
    // Thinner as it goes, and never less than it takes to be seen.
    line: Math.max(line * (1 - ((radius - ring.r) / (far - ring.r)) * 0.5), 3),
    balls: balls.map((ball, index) => {
      const gap = ring.r * KEPT
      const distance = Math.hypot(ball.x - ring.x, ball.y - ring.y)
      const from = Math.atan2(ball.y - ring.y, ball.x - ring.x)
      // A ball stays still until the ring reaches it.
      const met = Math.max(ring.r, distance - ball.r - gap)
      const turned = clamp(Math.log(radius / met) / 0.75)
      const angle = from + (((AIMS[index] ?? 0) * Math.PI) / 180 - from) * turned * (2 - turned)
      const away = Math.max(distance, radius + ball.r + gap)
      return { x: ring.x + Math.cos(angle) * away, y: ring.y + Math.sin(angle) * away, r: ball.r }
    }),
  }
}
