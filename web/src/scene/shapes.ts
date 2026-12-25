/** What more than one scene is drawn with. */

/** The line of a hill: a wave around `base`, `high` tall, with `turns` crests from edge to edge. */
export const wave = (base: number, high: number, turns: number, phase = 0) => (at: number) => base + Math.sin(at * Math.PI * 2 * turns + phase) * high

/** The ground under the line `top` draws from edge to edge, down to the bottom of the frame. */
export function ground(w: number, h: number, top: (at: number) => number): string {
  let path = `M0 ${h}L0 ${top(0).toFixed(1)}`
  for (let x = 4; x < w; x += 4) path += `L${x} ${top(x / w).toFixed(1)}`
  return `${path}L${w} ${top(1).toFixed(1)}L${w} ${h}Z`
}

/** A number from 0 to 1 that looks thrown, and is the same every time. */
export function thrown(seed: number): number {
  return seed - Math.floor(seed)
}
