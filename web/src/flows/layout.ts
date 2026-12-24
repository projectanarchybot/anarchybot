/** Where each step of a path is drawn, computed every time and never kept: columns by distance
 * from the start, the steps of a column centred on one line. */
import type { SendBack, Way } from '../lib/protocol'
import { columnsOf, groupsOf } from './path'

export const NODE_WIDTH = 188
export const NODE_HEIGHT = 148
const COLUMN = 256
const ROW = 230
/** Steps of one box are closer than the ways of a choice. */
const ROW_TOGETHER = 178
const EDGE = 24
const MIDDLE = 280
const BEND = 18
/** From a node to the bend of the way that leaves it. */
const LEAD = 34
/** How far a box of steps goes past them: to the sides, above with its name, and below. */
const BOX_SIDE = 16
const BOX_HEAD = 38
const BOX_FOOT = 26
const BOX_TOP = 20
/** How far under the steps the way back runs, and how much lower a second one does. */
const DROP = 70
const APART = 50
export const PILL_HEIGHT = 34

export type Spot = { x: number; y: number }
export type Box = { x: number; y: number; width: number; height: number }
/** `from` and `to` are the steps it joins: several where it leaves or reaches a box. */
export type Wire = { from: number[]; to: number[]; d: string }
/** A way back, and where its words are centred. */
export type Loop = { from: number; to: number; times: number; d: string; x: number; y: number }

type Drawn = { ways: Way[]; back?: SendBack }

export function layOut(steps: Drawn[]): { spots: Spot[]; boxes: Box[]; wires: Wire[]; loops: Loop[]; width: number; height: number } {
  const columns = columnsOf(steps)
  const sizes: number[] = []
  for (const column of columns) sizes[column] = (sizes[column] ?? 0) + 1
  const groups = groupsOf(steps, columns)
  const boxed = new Set(groups.map((group) => columns[group.members[0]!]!))
  const rowOf = (column: number) => (boxed.has(column) ? ROW_TOGETHER : ROW)
  /** From the middle of a column to the top of its first step. */
  const half = (column: number) => ((sizes[column]! - 1) * rowOf(column) + NODE_HEIGHT) / 2
  const tallest = Math.max(1, ...sizes.filter((_, column) => !boxed.has(column)))
  const middle = Math.max(MIDDLE, (tallest * ROW) / 2 + EDGE, ...[...boxed].map((column) => half(column) + BOX_HEAD + BOX_TOP))
  const placed: number[] = []
  const spots = columns.map((column) => {
    const row = placed[column] ?? 0
    placed[column] = row + 1
    return { x: EDGE + column * COLUMN, y: middle + (row - (sizes[column]! - 1) / 2) * rowOf(column) - NODE_HEIGHT / 2 }
  })
  const boxes = groups.map((group) => {
    const column = columns[group.members[0]!]!
    const x = EDGE + column * COLUMN - BOX_SIDE
    return { x, y: middle - half(column) - BOX_HEAD, width: NODE_WIDTH + BOX_SIDE * 2, height: half(column) * 2 + BOX_HEAD + BOX_FOOT }
  })
  /** Where a column ends, box and all. */
  const floor = sizes.map((_, column) => middle + half(column) + (boxed.has(column) ? BOX_FOOT : 0))
  const bottom = Math.max(...floor)

  const right = (step: number) => ({ x: spots[step]!.x + NODE_WIDTH, y: spots[step]!.y + NODE_HEIGHT / 2 })
  const left = (step: number) => ({ x: spots[step]!.x, y: spots[step]!.y + NODE_HEIGHT / 2 })
  /** A way that skips a column goes under the steps it would cross. */
  const wire = (from: number[], to: number[], start: Spot, end: Spot): Wire => {
    const [first, last] = [columns[from[0]!]!, columns[to[0]!]!]
    const crosses = columns.some((column, other) => column > first && column < last && Math.abs(spots[other]!.y + NODE_HEIGHT / 2 - start.y) < NODE_HEIGHT)
    return { from, to, d: crosses ? under(start, end, bottom + EDGE) : across(start, end) }
  }
  const inBox = new Set<string>()
  const boxWires = groups.flatMap((group, at) => {
    const box = boxes[at]!
    for (const member of group.members) inBox.add(`${group.from}-${member}`)
    const into = wire([group.from], group.members, right(group.from), { x: box.x, y: middle })
    if (group.to === undefined) return [into]
    for (const member of group.members) inBox.add(`${member}-${group.to}`)
    return [into, wire(group.members, [group.to], { x: box.x + box.width, y: middle }, left(group.to))]
  })
  const wires = steps.flatMap((step, from) =>
    step.ways.flatMap(({ to }) => (inBox.has(`${from}-${to}`) ? [] : [wire([from], [to], right(from), left(to))])),
  )

  let lanes = 0
  const loops = steps.flatMap((step, from): Loop[] => {
    if (!step.back) return []
    const { to, times } = step.back
    const [low, high] = [columns[to]!, columns[from]!]
    const lane = Math.max(...floor.slice(low, high + 1)) + DROP + APART * lanes
    lanes += 1
    const start = { x: spots[from]!.x + NODE_WIDTH / 2, y: spots[from]!.y + NODE_HEIGHT + 4 }
    const end = { x: spots[to]!.x + NODE_WIDTH / 2, y: spots[to]!.y + NODE_HEIGHT + 10 }
    const d =
      `M${start.x} ${start.y}V${lane - BEND}Q${start.x} ${lane} ${start.x - BEND} ${lane}H${end.x + BEND}Q${end.x} ${lane} ${end.x} ${lane - BEND}V${end.y}` +
      `M${end.x - 8} ${end.y + 8}L${end.x} ${end.y - 2}L${end.x + 8} ${end.y + 8}`
    return [{ from, to, times, d, x: (start.x + end.x) / 2, y: lane + 16 }]
  })

  return {
    spots,
    boxes,
    wires: [...boxWires, ...wires],
    loops,
    width: EDGE * 2 + Math.max(0, ...columns) * COLUMN + NODE_WIDTH + (boxed.has(Math.max(0, ...columns)) ? BOX_SIDE : 0),
    height: Math.max(bottom + EDGE * 3, ...loops.map((loop) => loop.y + PILL_HEIGHT + EDGE)),
  }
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
