// What a board does with its pieces, with no screen: what a stroke becomes, how the changes of
// others join, how one is taken back and where the arrows lead.
import type { BoardView, BoardPiece } from '../../lib/protocol'
import { apart, type Point } from '../touches'

export type { Point }
export type Box = { left: number; top: number; width: number; height: number }
/** Pieces put and pieces taken off, as the server is told. */
export type Change = { put: BoardPiece[]; removed: string[] }

const NOTE = { w: 116, h: 84 }
/** How far apart a new note lands from one that starts where it would. */
const ASIDE = 24
/** A stroke shorter than this is not made straight. */
const LONG_ENOUGH = 24
const SMALLEST_BOX = 32
/** How near a stroke has to pass by each corner of a box, as a part of its shorter side. */
const CORNER = 0.15
/** The points of a drawing closer than this to the straight way between their neighbours say nothing. */
const ROUGH = 1.5

const span = (a: Point, b: Point) => apart([a, b])

function bounds(points: Point[]): Box {
  let left = Infinity
  let top = Infinity
  let right = -Infinity
  let bottom = -Infinity
  for (const { x, y } of points) {
    left = Math.min(left, x)
    top = Math.min(top, y)
    right = Math.max(right, x)
    bottom = Math.max(bottom, y)
  }
  return { left, top, width: right - left, height: bottom - top }
}

/** How far a point is from the straight way between two others. */
function off(point: Point, from: Point, to: Point): number {
  const long = span(from, to)
  if (long === 0) return span(point, from)
  return Math.abs((to.x - from.x) * (from.y - point.y) - (from.x - point.x) * (to.y - from.y)) / long
}

/** The points that say the shape of the stroke, without those that only repeat it. */
function simplified(points: Point[]): Point[] {
  const kept = new Set([0, points.length - 1])
  const stretches: [number, number][] = [[0, points.length - 1]]
  for (let stretch = stretches.pop(); stretch; stretch = stretches.pop()) {
    const [from, to] = stretch
    let worst = ROUGH
    let at = -1
    for (let index = from + 1; index < to; index++) {
      const far = off(points[index]!, points[from]!, points[to]!)
      if (far > worst) [worst, at] = [far, index]
    }
    if (at < 0) continue
    kept.add(at)
    stretches.push([from, at], [at, to])
  }
  return points.filter((_, index) => kept.has(index))
}

/** A line when the stroke goes one way, a box when it goes round one, and else the drawing itself. */
export function recognized(stroke: Point[]): Pick<BoardPiece, 'kind' | 'x' | 'y' | 'w' | 'h' | 'points'> {
  const first = stroke[0]!
  const last = stroke.at(-1)!
  const length = stroke.reduce((sum, point, index) => sum + (index ? span(stroke[index - 1]!, point) : 0), 0)
  const straight = span(first, last)
  const { left, top, width, height } = bounds(stroke)
  const x = Math.round(left)
  const y = Math.round(top)
  const w = Math.round(width)
  const h = Math.round(height)
  if (straight >= LONG_ENOUGH && length <= straight * 1.08) {
    const from = { x: Math.round(first.x), y: Math.round(first.y) }
    return { kind: 'line', ...from, points: [0, 0, Math.round(last.x) - from.x, Math.round(last.y) - from.y] }
  }
  const around = 2 * (width + height)
  const near = CORNER * Math.min(width, height)
  const closed = straight < Math.max(width, height) * 0.2
  const corners = [
    { x: left, y: top },
    { x: left + width, y: top },
    { x: left, y: top + height },
    { x: left + width, y: top + height },
  ]
  const square = corners.every((corner) => stroke.some((point) => span(point, corner) <= near))
  if (closed && square && Math.min(width, height) >= SMALLEST_BOX && length > around * 0.85 && length < around * 1.25) return { kind: 'box', x, y, w, h }
  const points = simplified(stroke).flatMap((point) => [Math.round(point.x) - x, Math.round(point.y) - y])
  return { kind: 'draw', x, y, w, h, points }
}

/** The room a piece takes: of one made of points, the room they take. */
export function extent(piece: BoardPiece): Box {
  if (!piece.points?.length) return { left: piece.x, top: piece.y, width: piece.w ?? 0, height: piece.h ?? 0 }
  const points: Point[] = []
  for (let at = 0; at + 1 < piece.points.length; at += 2) points.push({ x: piece.x + piece.points[at]!, y: piece.y + piece.points[at + 1]! })
  return bounds(points)
}

/** The board with what was put in the place of the piece of its id, or added, and without what was removed. */
export function changed(pieces: BoardPiece[], { put, removed }: Change): BoardPiece[] {
  const news = new Map(put.map((piece) => [piece.id, piece]))
  const gone = new Set(removed)
  const next: BoardPiece[] = []
  for (const piece of pieces) {
    if (!gone.has(piece.id)) next.push(news.get(piece.id) ?? piece)
    news.delete(piece.id)
  }
  return [...next, ...news.values()]
}

/** What takes a change back, told before it is made. */
export function undoOf(pieces: BoardPiece[], { put, removed }: Change): Change {
  const before = new Map(pieces.map((piece) => [piece.id, piece]))
  const touched = [...put.map((piece) => piece.id), ...removed]
  return {
    put: touched.flatMap((id) => before.get(id) ?? []),
    removed: put.map((piece) => piece.id).filter((id) => !before.has(id)),
  }
}

/** What the server told, over what is on screen: `held` are being moved or are on their way there. */
export function merged(pieces: BoardPiece[], { full, pieces: put, removed }: Pick<BoardView, 'full' | 'pieces' | 'removed'>, held: ReadonlySet<string>): BoardPiece[] {
  const free = (id: string) => !held.has(id)
  const told = new Set(put.map((piece) => piece.id))
  const gone = full ? pieces.map((piece) => piece.id).filter((id) => !told.has(id)) : removed
  return changed(pieces, { put: put.filter((piece) => free(piece.id)), removed: gone.filter(free) })
}

const middle = (piece: BoardPiece): Point => {
  const { left, top, width, height } = extent(piece)
  return { x: left + width / 2, y: top + height / 2 }
}

export type Arrow = 'ArrowLeft' | 'ArrowRight' | 'ArrowUp' | 'ArrowDown'

export const STEPS: Record<Arrow, Point> = { ArrowLeft: { x: -1, y: 0 }, ArrowRight: { x: 1, y: 0 }, ArrowUp: { x: 0, y: -1 }, ArrowDown: { x: 0, y: 1 } }

/** The piece an arrow leads to from another: ahead of it, the less aside the better. */
export function nextTo(pieces: BoardPiece[], from: BoardPiece, arrow: Arrow): BoardPiece | undefined {
  const way = STEPS[arrow]
  const start = middle(from)
  let best: BoardPiece | undefined
  let least = Infinity
  for (const piece of pieces) {
    const { x, y } = middle(piece)
    const ahead = (x - start.x) * way.x + (y - start.y) * way.y
    const aside = Math.abs((x - start.x) * way.y - (y - start.y) * way.x)
    if (piece.id === from.id || ahead <= 0) continue
    if (ahead + 2 * aside < least) [best, least] = [piece, ahead + 2 * aside]
  }
  return best
}

/** Where a new note goes, around `middle`, without hiding one that starts in the same place. */
export function noteAt(pieces: BoardPiece[], { x, y }: Point): Point {
  const at = { x: Math.round(x - NOTE.w / 2), y: Math.round(y - NOTE.h / 2) }
  while (pieces.some((piece) => piece.x === at.x && piece.y === at.y)) {
    at.x += ASIDE
    at.y += ASIDE
  }
  return at
}

export const NOTE_SIZE = NOTE
