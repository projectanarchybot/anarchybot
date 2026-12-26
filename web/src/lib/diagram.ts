// Reads the text of a diagram block, in the common way of writing flows, sequences and time lines.
// Strict on purpose: a line that is not understood leaves the whole block as text.

export type Shape = 'box' | 'round' | 'choice'
export type Box = { id: string; label: string; shape: Shape }
export type Link = { from: string; to: string; label?: string; head: boolean; dashed: boolean }
export type Said = { from: number; to: number; text: string; dashed: boolean } | { over: number[]; text: string }
export type Moment = { when: string; what: string[] }

export type Diagram =
  | { kind: 'flow'; across: boolean; boxes: Box[]; links: Link[] }
  | { kind: 'sequence'; who: string[]; said: Said[] }
  | { kind: 'timeline'; title?: string; moments: Moment[] }

/** Past these a drawing helps nobody, and takes long to lay out. */
const MOST_BOXES = 60
const MOST_LINKS = 120
const MOST_LINES = 200

/** The written lines, without comments and the ends some put on each. */
const written = (text: string): string[] =>
  text
    .split('\n')
    .map((line) => line.trim().replace(/;$/, '').trim())
    .filter((line) => line !== '' && !line.startsWith('%%'))

export function readDiagram(text: string): Diagram | undefined {
  const lines = written(text)
  const [first, ...rest] = lines
  if (first === undefined || rest.length === 0 || lines.length > MOST_LINES) return undefined
  const flow = /^(?:flowchart|graph)\s+(TD|TB|BT|LR|RL)$/i.exec(first)
  if (flow) return readFlow(rest, /^(?:LR|RL)$/i.test(flow[1]!))
  if (/^sequenceDiagram$/i.test(first)) return readSequence(rest)
  if (/^timeline$/i.test(first)) return readTimeline(rest)
  return undefined
}

/** `-->`, `---`, `-.->`, `==>`, with what is said over it between bars or between the two halves. */
const ARROW = /^\s*(?:(--|==|-\.)\s+([^-=.|>][^|>]*?)\s+(-->|==>|\.->|---)|(-->|---|==>|===|-\.->|-\.-))(?:\s*\|([^|]*)\|)?\s*/u
const ID = /^\s*([\p{L}\p{N}_]+)/u
/** Each shape by what opens and closes it, the longest first. */
const SHAPES: [string, string, Shape][] = [
  ['((', '))', 'round'],
  ['([', '])', 'round'],
  ['[', ']', 'box'],
  ['(', ')', 'round'],
  ['{', '}', 'choice'],
]

const unquoted = (label: string): string => label.trim().replace(/^"(.*)"$/, '$1').replace(/<br\s*\/?>/gi, ' ')

function readFlow(lines: string[], across: boolean): Diagram | undefined {
  const boxes = new Map<string, Box>()
  const links: Link[] = []

  /** A box by its id, with the label and shape the first writing of them gave it. */
  function readBox(line: string): { id: string; rest: string } | undefined {
    const found = ID.exec(line)
    if (!found) return undefined
    const id = found[1]!
    let rest = line.slice(found[0].length)
    const shape = SHAPES.find(([open]) => rest.startsWith(open))
    let label: string | undefined
    if (shape) {
      const [open, close] = shape
      const end = rest.indexOf(close, open.length)
      if (end < 0) return undefined
      label = unquoted(rest.slice(open.length, end))
      rest = rest.slice(end + close.length)
    }
    const known = boxes.get(id)
    if (!known) boxes.set(id, { id, label: label ?? id, shape: shape?.[2] ?? 'box' })
    else if (label !== undefined) Object.assign(known, { label, shape: shape![2] })
    return { id, rest }
  }

  for (const line of lines) {
    // How it looks is ours to decide.
    if (/^(?:style|classDef|class|linkStyle)\s/.test(line)) continue
    const first = readBox(line)
    if (!first) return undefined
    for (let box = first; box.rest.trim() !== ''; ) {
      const arrow: RegExpExecArray | null = ARROW.exec(box.rest)
      if (!arrow) return undefined
      const next: typeof first | undefined = readBox(box.rest.slice(arrow[0].length))
      if (!next) return undefined
      const [, opener, spoken, closer, plain, piped] = arrow
      const mark = plain ?? `${opener}${closer}`
      const label = unquoted(piped ?? spoken ?? '')
      links.push({ from: box.id, to: next.id, ...(label && { label }), head: mark.endsWith('>'), dashed: mark.includes('.') })
      box = next
    }
    if (boxes.size > MOST_BOXES || links.length > MOST_LINKS) return undefined
  }
  return links.length === 0 ? undefined : { kind: 'flow', across, boxes: [...boxes.values()], links }
}

const MESSAGE = /^([^-:]+?)\s*(--?>>?|--?x|--?\))\s*[+-]?\s*([^:]+?)\s*:\s*(.*)$/
const PARTICIPANT = /^(?:participant|actor)\s+(.+?)(?:\s+as\s+(.+))?$/i
const NOTE = /^note\s+(?:over|left of|right of)\s+([^:]+):\s*(.*)$/i

function readSequence(lines: string[]): Diagram | undefined {
  const ids: string[] = []
  const who: string[] = []
  const said: Said[] = []

  function at(id: string, name?: string): number {
    const found = ids.indexOf(id)
    if (found >= 0) return found
    ids.push(id)
    who.push(name ?? id)
    return ids.length - 1
  }

  for (const line of lines) {
    if (/^autonumber$/i.test(line) || /^(?:activate|deactivate)\s/i.test(line)) continue
    const participant = PARTICIPANT.exec(line)
    const note = NOTE.exec(line)
    const message = MESSAGE.exec(line)
    if (participant) at(participant[1]!.trim(), participant[2]?.trim())
    else if (note) said.push({ over: note[1]!.split(',').map((one) => at(one.trim())), text: note[2]!.trim() })
    else if (message) said.push({ from: at(message[1]!.trim()), to: at(message[3]!.trim()), text: message[4]!.trim(), dashed: message[2]!.startsWith('--') })
    else return undefined
    if (who.length > MOST_BOXES / 4 || said.length > MOST_LINKS) return undefined
  }
  return said.length === 0 ? undefined : { kind: 'sequence', who, said }
}

function readTimeline(lines: string[]): Diagram | undefined {
  let title: string | undefined
  const moments: Moment[] = []
  for (const line of lines) {
    const titled = /^title\s+(.+)$/i.exec(line)
    if (titled && moments.length === 0) title = titled[1]
    else if (line.startsWith(':')) {
      const last = moments.at(-1)
      if (!last) return undefined
      last.what.push(...partsOf(line.slice(1)))
    } else if (line.includes(':')) {
      const [when, ...what] = line.split(/\s+:\s+|\s*:\s+/)
      moments.push({ when: when!.trim(), what: what.flatMap(partsOf) })
    } else return undefined
    if (moments.length > MOST_BOXES) return undefined
  }
  return moments.length === 0 || moments.some((one) => one.what.length === 0) ? undefined : { kind: 'timeline', title, moments }
}

const partsOf = (text: string): string[] => text.split(/\s+:\s+/).map((one) => one.trim()).filter(Boolean)
