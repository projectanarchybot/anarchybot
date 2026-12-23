/** Where each step of a path is drawn, computed every time and never kept: columns by distance
 * from the start, the steps of a column centred on one line. */
import type { Way } from '../lib/protocol'
import { columnsOf } from './path'

export const NODE_WIDTH = 188
export const NODE_HEIGHT = 148
const COLUMN = 256
const ROW = 230
const EDGE = 24
const MIDDLE = 280
const BEND = 18
/** From a node to the bend of the way that leaves it. */
const LEAD = 34

export type Spot = { x: number; y: number }
export type Wire = { from: number; to: number; d: string }

export function layOut(steps: { ways: Way[] }[]): { spots: Spot[]; wires: Wire[]; width: number; height: number } {
  const columns = columnsOf(steps)
  const sizes: number[] = []
  for (const column of columns) sizes[column] = (sizes[column] ?? 0) + 1
  const tallest = Math.max(1, ...sizes)
  const middle = Math.max(MIDDLE, (tallest * ROW) / 2 + EDGE)
  const placed: number[] = []
  const spots = columns.map((column) => {
    const row = placed[column] ?? 0
    placed[column] = row + 1
    return { x: EDGE + column * COLUMN, y: middle + (row - (sizes[column]! - 1) / 2) * ROW - NODE_HEIGHT / 2 }
  })
  const bottom = middle + ((tallest - 1) * ROW + NODE_HEIGHT) / 2
  const wires = steps.flatMap((step, from) =>
    step.ways.map(({ to }) => {
      const start = { x: spots[from]!.x + NODE_WIDTH, y: spots[from]!.y + NODE_HEIGHT / 2 }
      const end = { x: spots[to]!.x, y: spots[to]!.y + NODE_HEIGHT / 2 }
      // A way that skips a column goes under the steps it would cross.
      const crosses = columns.some((column, other) => column > columns[from]! && column < columns[to]! && Math.abs(spots[other]!.y - spots[from]!.y) < NODE_HEIGHT)
      return { from, to, d: crosses ? under(start, end, bottom + EDGE) : across(start, end) }
    }),
  )
  return { spots, wires, width: EDGE * 2 + Math.max(0, ...columns) * COLUMN + NODE_WIDTH, height: bottom + EDGE * 3 }
}

/** Along, up or down where it has to, and along again. */
function across(start: Spot, end: Spot): string {
  if (start.y === end.y) return `M${start.x} ${start.y}H${end.x}`
  return `M${start.x} ${start.y}${turns(start.x + LEAD, start.y, end.y)}H${end.x}`
}

const under = (start: Spot, end: Spot, lane: number): string =>
  `M${start.x} ${start.y}${turns(start.x + LEAD, start.y, lane)}${turns(end.x - LEAD / 2, lane, end.y)}H${end.x}`

/** From a line at `y` to one at `next`, bending round at `x`. */
function turns(x: number, y: number, next: number): string {
  const sign = next > y ? 1 : -1
  const bend = Math.min(BEND, Math.abs(next - y) / 2)
  return `H${x - bend}Q${x} ${y} ${x} ${y + sign * bend}V${next - sign * bend}Q${x} ${next} ${x + bend} ${next}`
}
