// Where everything of a diagram goes, as boxes, strokes and words for the drawing to show.
import type { Diagram, Shape } from './diagram'

export type Placed = { x: number; y: number; width: number; height: number; shape: Shape }
export type Stroke = { d: string; head?: boolean; dashed?: boolean }
/** Words centred on `x`, or starting there with `left`. */
export type Words = { x: number; y: number; text: string; left?: boolean; strong?: boolean; over?: boolean }
export type Drawing = { width: number; height: number; boxes: Placed[]; strokes: Stroke[]; words: Words[] }

export type Measure = (text: string) => number

const LINE = 18
const PAD = 12
const GAP = 28
/** The widest a line of words in a box may be before it breaks. */
const WRAP = 200

/** Breaks between words; a word longer than the line stays whole. */
function wrap(text: string, most: number, measure: Measure): string[] {
  const lines: string[] = []
  let line = ''
  for (const word of text.split(/\s+/)) {
    const next = line ? `${line} ${word}` : word
    if (line && measure(next) > most) {
      lines.push(line)
      line = word
    } else line = next
  }
  return [...lines, line]
}

const widest = (lines: string[], measure: Measure): number => Math.ceil(Math.max(...lines.map(measure)))

/** Puts lines one under the other, the first with its middle at `top`. */
const stacked = (lines: string[], x: number, top: number, more: Partial<Words> = {}): Words[] =>
  lines.map((text, at) => ({ x, y: top + at * LINE, text, ...more }))

export function layOut(diagram: Diagram, measure: Measure): Drawing {
  if (diagram.kind === 'flow') return flow(diagram, measure)
  if (diagram.kind === 'sequence') return sequence(diagram, measure)
  return timeline(diagram, measure)
}

type Sized = { lines: string[]; width: number; height: number; shape: Shape; x: number; y: number; rank: number }

/** Each box one rank below the lowest that leads to it. A link that goes back to where it came from is left out of this. */
function ranks(ids: string[], links: { from: string; to: string }[]): { rank: Map<string, number>; back: Set<number> } {
  const out = new Map<string, number[]>(ids.map((id) => [id, []]))
  links.forEach((link, at) => out.get(link.from)!.push(at))
  const back = new Set<number>()
  const state = new Map<string, 'open' | 'done'>()
  const order: string[] = []
  const visit = (id: string) => {
    state.set(id, 'open')
    for (const at of out.get(id)!) {
      const to = links[at]!.to
      if (state.get(to) === 'open') back.add(at)
      else if (!state.has(to)) visit(to)
    }
    state.set(id, 'done')
    order.push(id)
  }
  for (const id of ids) if (!state.has(id)) visit(id)
  const rank = new Map(ids.map((id) => [id, 0]))
  for (const id of order.reverse())
    for (const at of out.get(id)!) if (!back.has(at)) rank.set(links[at]!.to, Math.max(rank.get(links[at]!.to)!, rank.get(id)! + 1))
  return { rank, back }
}

/** Where the line from the middle of a box towards a point leaves it. */
function edgeOf(box: Sized, towards: { x: number; y: number }): { x: number; y: number } {
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2]
  const [dx, dy] = [towards.x - x, towards.y - y]
  const part = 1 / Math.max(Math.abs(dx) / (box.width / 2), Math.abs(dy) / (box.height / 2), 1)
  return { x: x + dx * part, y: y + dy * part }
}

const middle = (box: Sized) => ({ x: box.x + box.width / 2, y: box.y + box.height / 2 })

function flow(diagram: Extract<Diagram, { kind: 'flow' }>, measure: Measure): Drawing {
  const { across } = diagram
  const sized = new Map<string, Sized>()
  for (const box of diagram.boxes) {
    const lines = wrap(box.label, WRAP, measure)
    const extra = box.shape === 'choice' ? 24 : 0
    sized.set(box.id, {
      lines,
      shape: box.shape,
      width: Math.max(72, widest(lines, measure) + 2 * PAD + 4 + extra),
      height: lines.length * LINE + 2 * PAD,
      x: 0,
      y: 0,
      rank: 0,
    })
  }
  const { rank, back } = ranks([...sized.keys()], diagram.links)
  const rows: Sized[][] = []
  for (const [id, box] of sized) {
    box.rank = rank.get(id)!
    ;(rows[box.rank] ??= []).push(box)
  }
  // Along the ranks is `long`, across one rank is `broad`; turned sideways, width and height swap.
  const long = (box: Sized) => (across ? box.width : box.height)
  const broad = (box: Sized) => (across ? box.height : box.width)
  const centre = new Map<Sized, number>()
  const breadth = Math.max(...rows.map((row) => row.reduce((sum, box) => sum + broad(box), 0) + GAP * (row.length - 1)))
  /** Links that go back go round the side, so the drawing keeps room there. */
  const round = back.size > 0 ? 40 : 0
  let along = PAD
  rows.forEach((row, at) => {
    if (at > 0) {
      // Each goes near the boxes above that lead to it, which keeps the lines from crossing.
      const pull = (box: Sized) => {
        const above = diagram.links.filter((link) => sized.get(link.to) === box).map((link) => centre.get(sized.get(link.from)!)).filter((one) => one !== undefined)
        return above.length ? above.reduce((sum, one) => sum + one, 0) / above.length : breadth / 2
      }
      row.sort((a, b) => pull(a) - pull(b))
    }
    let offset = PAD + (breadth - row.reduce((sum, box) => sum + broad(box), 0) - GAP * (row.length - 1)) / 2
    const deep = Math.max(...row.map(long))
    for (const box of row) {
      centre.set(box, offset + broad(box) / 2)
      const start = along + (deep - long(box)) / 2
      if (across) [box.x, box.y] = [start, offset]
      else [box.x, box.y] = [offset, start]
      offset += broad(box) + GAP
    }
    along += deep + 2 * GAP
  })
  along += PAD - 2 * GAP

  const strokes: Stroke[] = []
  const words: Words[] = []
  diagram.links.forEach((link, at) => {
    const [from, to] = [sized.get(link.from)!, sized.get(link.to)!]
    const curved = back.has(at) || from.rank === to.rank
    const bend = curved ? { x: (middle(from).x + middle(to).x) / 2 + (across ? 0 : 2 * round + from.width / 2), y: (middle(from).y + middle(to).y) / 2 + (across ? 2 * round + from.height / 2 : 0) } : undefined
    const start = edgeOf(from, bend ?? middle(to))
    const end = edgeOf(to, bend ?? middle(from))
    const d = bend ? `M ${start.x} ${start.y} Q ${bend.x} ${bend.y} ${end.x} ${end.y}` : `M ${start.x} ${start.y} L ${end.x} ${end.y}`
    strokes.push({ d, head: link.head, dashed: link.dashed })
    if (link.label) {
      const spot = bend ? { x: (start.x + 2 * bend.x + end.x) / 4, y: (start.y + 2 * bend.y + end.y) / 4 } : { x: (start.x + end.x) / 2, y: (start.y + end.y) / 2 }
      words.push({ ...spot, text: link.label, over: true })
    }
  })

  const boxes: Placed[] = []
  for (const box of sized.values()) {
    boxes.push({ x: box.x, y: box.y, width: box.width, height: box.height, shape: box.shape })
    words.push(...stacked(box.lines, box.x + box.width / 2, box.y + PAD + LINE / 2))
  }
  const room = breadth + 2 * PAD + 2 * round
  return { width: across ? along : room, height: across ? room : along, boxes, strokes, words }
}

function sequence({ who, said }: Extract<Diagram, { kind: 'sequence' }>, measure: Measure): Drawing {
  const names = who.map((name) => wrap(name, 120, measure))
  const column = Math.max(130, ...names.map((lines) => widest(lines, measure) + 3 * PAD))
  const head = Math.max(...names.map((lines) => lines.length)) * LINE + PAD + 4
  const centre = (at: number) => PAD + column * at + column / 2
  const boxes: Placed[] = []
  const strokes: Stroke[] = []
  const words: Words[] = []
  names.forEach((lines, at) => {
    boxes.push({ x: centre(at) - column / 2 + PAD / 2, y: PAD, width: column - PAD, height: head, shape: 'box' })
    words.push(...stacked(lines, centre(at), PAD + (head - (lines.length - 1) * LINE) / 2, { strong: true }))
  })

  let y = PAD + head + PAD
  for (const one of said) {
    if ('over' in one) {
      const [first, last] = [Math.min(...one.over), Math.max(...one.over)]
      const lines = wrap(one.text, (last - first + 1) * column - 3 * PAD, measure)
      const height = lines.length * LINE + PAD
      boxes.push({ x: centre(first) - column / 2 + PAD / 2, y, width: (last - first + 1) * column - PAD, height, shape: 'round' })
      words.push(...stacked(lines, (centre(first) + centre(last)) / 2, y + PAD / 2 + LINE / 2))
      y += height + PAD
      continue
    }
    const self = one.from === one.to
    const lines = wrap(one.text, self ? column - 2 * PAD : Math.abs(one.to - one.from) * column - 2 * PAD, measure)
    const [from, to] = [centre(one.from), centre(one.to)]
    const at = y + lines.length * LINE
    if (self) {
      strokes.push({ d: `M ${from} ${at} h 28 v 16 h -28`, head: true, dashed: one.dashed })
      words.push(...stacked(lines, from + PAD / 2, y + LINE / 2, { left: true }))
    } else {
      strokes.push({ d: `M ${from} ${at} L ${to} ${at}`, head: true, dashed: one.dashed })
      words.push(...stacked(lines, (from + to) / 2, y + LINE / 2))
    }
    y = at + (self ? 16 : 0) + PAD + 4
  }
  const height = y + PAD
  who.forEach((_, at) => strokes.unshift({ d: `M ${centre(at)} ${PAD + head} L ${centre(at)} ${height - PAD}`, dashed: true }))
  return { width: column * who.length + 2 * PAD, height, boxes, strokes, words }
}

const TIMELINE_WIDTH = 320

function timeline({ title, moments }: Extract<Diagram, { kind: 'timeline' }>, measure: Measure): Drawing {
  const boxes: Placed[] = []
  const strokes: Stroke[] = []
  const words: Words[] = []
  const left = PAD + 24
  let y = PAD
  if (title) {
    const lines = wrap(title, TIMELINE_WIDTH - 2 * PAD, measure)
    words.push(...stacked(lines, PAD, y + LINE / 2, { left: true, strong: true }))
    y += lines.length * LINE + PAD
  }
  const spine = PAD + 6
  const top = y + LINE / 2
  let last = top
  for (const moment of moments) {
    last = y + LINE / 2
    boxes.push({ x: spine - 5, y: last - 5, width: 10, height: 10, shape: 'round' })
    words.push({ x: left, y: last, text: moment.when, left: true, strong: true })
    y += LINE
    for (const what of moment.what) {
      const lines = wrap(what, TIMELINE_WIDTH - left - PAD, measure)
      words.push(...stacked(lines, left, y + LINE / 2, { left: true }))
      y += lines.length * LINE
    }
    y += PAD
  }
  strokes.push({ d: `M ${spine} ${top} L ${spine} ${last}` })
  return { width: TIMELINE_WIDTH, height: y, boxes, strokes, words }
}
