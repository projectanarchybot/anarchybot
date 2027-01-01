/** Points a person puts on a picture to say something about each, as parts of 100 of its sides. */
import { inside, type Piece } from './crop'

export type Mark = { x: number; y: number; said: string }

/** How much of the shorter side of the picture goes around a point. */
const AROUND = 0.3

/** A point moved by the arrows stays on the picture. */
export const moved = (mark: Mark, x: number, y: number): Mark => {
  const within = (value: number) => Math.min(100, Math.max(0, value))
  return { ...mark, x: within(mark.x + x), y: within(mark.y + y) }
}

/** The square of the picture, in its own pixels, that shows what a point is at. */
export function around(mark: Mark, width: number, height: number): Piece {
  const side = Math.max(1, Math.round(Math.min(width, height) * AROUND))
  const x = Math.round((mark.x / 100) * width - side / 2)
  const y = Math.round((mark.y / 100) * height - side / 2)
  return inside({ x, y, width: side, height: side }, { width, height })
}
