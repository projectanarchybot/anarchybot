/** Which square of a picture shows, as it is moved and brought nearer. */

/** How far the picture can be brought: a square this many times smaller than its short side. */
export const MOST_ZOOM = 4

export type Size = { width: number; height: number }
/** The middle of the square, in points of the picture. */
export type Crop = { x: number; y: number; zoom: number }

export const whole = ({ width, height }: Size): Crop => ({ x: width / 2, y: height / 2, zoom: 1 })

export const sideOf = ({ width, height }: Size, zoom: number): number => Math.min(width, height) / zoom

/** Brought back inside: nothing outside the picture ever shows. */
export function held(size: Size, { x, y, zoom }: Crop): Crop {
  const near = Math.min(MOST_ZOOM, Math.max(1, zoom))
  const half = sideOf(size, near) / 2
  const inside = (at: number, length: number) => Math.min(length - half, Math.max(half, at))
  return { x: inside(x, size.width), y: inside(y, size.height), zoom: near }
}

/** Moved by so many parts of the square: the picture follows the finger, so the square goes the other way. */
export function dragged(size: Size, crop: Crop, right: number, down: number): Crop {
  const side = sideOf(size, crop.zoom)
  return held(size, { ...crop, x: crop.x - right * side, y: crop.y - down * side })
}
