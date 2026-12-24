/** A piece of a picture, chosen on it as shown and cut from it at its own size. */

export type Piece = { x: number; y: number; width: number; height: number }
type Size = { width: number; height: number }

/** Keeps a piece inside a picture of this size, at least one pixel on each side. */
export function inside({ x, y, width, height }: Piece, picture: Size): Piece {
  const within = (value: number, least: number, most: number) => Math.min(most, Math.max(least, value))
  const wide = within(width, 1, picture.width)
  const high = within(height, 1, picture.height)
  return { x: within(x, 0, picture.width - wide), y: within(y, 0, picture.height - high), width: wide, height: high }
}

/** Between where the drag began and where it is, however it went. */
export const dragged = (from: { x: number; y: number }, to: { x: number; y: number }): Piece => ({
  x: Math.min(from.x, to.x),
  y: Math.min(from.y, to.y),
  width: Math.abs(to.x - from.x),
  height: Math.abs(to.y - from.y),
})

/**
 * A piece of the picture as shown, in the pixels of the picture itself, whatever the zoom of the
 * page or how many screens it took.
 */
export function cut(piece: Piece, shown: Size, picture: Size): Piece {
  const across = picture.width / shown.width
  const down = picture.height / shown.height
  const whole = (value: number) => Math.round(value)
  return inside({ x: whole(piece.x * across), y: whole(piece.y * down), width: whole(piece.width * across), height: whole(piece.height * down) }, picture)
}
