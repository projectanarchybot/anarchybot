/** What the fingers do to the picture of a page: enlarge it, walk over it, and move a pointer. */

export type Point = { x: number; y: number }
export type Box = { width: number; height: number }
/** How much the picture is enlarged, and how far it was moved from the middle of its room. */
export type Zoom = { by: number; x: number; y: number }

export const WHOLE: Zoom = { by: 1, x: 0, y: 0 }
export const MOST_ZOOM = 4
/** A finger that goes further than this is not holding or tapping. */
const STILL = 8
/** The least side a box is pressed by a finger with, in pixels of the screen. */
const TOUCH = 44

/** Where a page of this size stands in the room: its scale, and where its corner is. */
export function placed({ by, x, y }: Zoom, room: Box, page: Box) {
  // The whole page, as big as fits, then enlarged.
  const scale = (Math.min(room.width / page.width, room.height / page.height) || 1) * by
  return { scale, left: (room.width - page.width * scale) / 2 + x, top: (room.height - page.height * scale) / 2 + y }
}

/** Never moved past the edge of what was enlarged. */
function kept(zoom: Zoom, room: Box, page: Box): Zoom {
  const { scale } = placed(zoom, room, page)
  const most = (side: 'width' | 'height') => Math.max(0, (page[side] * scale - room[side]) / 2)
  const within = (value: number, limit: number) => Math.min(limit, Math.max(-limit, value))
  return { by: zoom.by, x: within(zoom.x, most('width')), y: within(zoom.y, most('height')) }
}

export const walked = (zoom: Zoom, dx: number, dy: number, room: Box, page: Box): Zoom => kept({ by: zoom.by, x: zoom.x + dx, y: zoom.y + dy }, room, page)

const apart = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y)
const between = (a: Point, b: Point): Point => ({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 })

/** Two fingers went from `before` to `after`, in the room: what was between them stays between them. */
export function pinched(zoom: Zoom, before: [Point, Point], after: [Point, Point], room: Box, page: Box): Zoom {
  const by = Math.min(MOST_ZOOM, Math.max(1, zoom.by * (apart(...after) / (apart(...before) || 1))))
  const grown = by / zoom.by
  const from = between(...before)
  const to = between(...after)
  // Measured from the middle of the room, which `x` and `y` are too.
  const x = to.x - room.width / 2 - (from.x - room.width / 2 - zoom.x) * grown
  const y = to.y - room.height / 2 - (from.y - room.height / 2 - zoom.y) * grown
  return kept({ by, x, y }, room, page)
}

/** The page brought to a box of it and enlarged until a finger can press it, never past the room.
 * What is inside a frame cannot be measured, and is smaller than the frame: it fills the room. */
export function onto(box: Box & Point & { framed: boolean }, room: Box, page: Box): Zoom {
  const whole = placed(WHOLE, room, page).scale
  const fits = Math.min(room.width / (box.width * whole), room.height / (box.height * whole))
  const wanted = box.framed ? fits : TOUCH / (Math.min(box.width, box.height) * whole)
  const by = Math.min(MOST_ZOOM, Math.max(1, Math.min(wanted, fits)))
  const from = (side: 'width' | 'height', start: number) => (page[side] / 2 - start - box[side] / 2) * whole * by
  return kept({ by, x: from('width', box.x), y: from('height', box.y) }, room, page)
}

export const moved = (from: Point, to: Point): boolean => apart(from, to) > STILL

/** The pointer, in the pixels of the page, after a finger went `dx` and `dy` on the screen. */
export const pointed = ({ x, y }: Point, dx: number, dy: number, scale: number, page: Box): Point => ({
  x: Math.min(page.width - 1, Math.max(0, x + dx / scale)),
  y: Math.min(page.height - 1, Math.max(0, y + dy / scale)),
})
