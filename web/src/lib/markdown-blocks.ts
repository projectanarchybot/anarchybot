import { nameOf, readInline, unescaped, type Inline, type Known } from './markdown-inline'

export type Cell = { align: 'left' | 'center' | 'right' | undefined; tokens: Inline[] }
export type Item = { task: boolean; checked: boolean; text: string; tokens: Block[] }

/** What an answer is made of, one under the other. `raw` is the text it was read from. */
export type Block = { raw: string } & (
  | { type: 'space' | 'hr' | 'def' }
  /** `text` is a line of a list with nothing between its items, which is no paragraph. */
  | { type: 'paragraph' | 'text'; tokens: Inline[] }
  | { type: 'heading'; depth: number; tokens: Inline[] }
  /** `open` while the closing mark has not arrived. */
  | { type: 'code'; text: string; lang?: string; open?: true }
  | { type: 'formula'; text: string; open?: true }
  | { type: 'list'; start: number | undefined; items: Item[] }
  | { type: 'blockquote'; tokens: Block[] }
  | { type: 'table'; header: Cell[]; rows: Cell[][] }
)

const FENCE = /^ {0,3}(?:(`{3,})[^`]*|(~{3,}).*)$/
const HEADING = /^ {0,3}(#{1,6})(?:[ \t]+(.*))?$/
const RULE = /^ {0,3}(?:(?:-[ \t]*){3,}|(?:_[ \t]*){3,}|(?:\*[ \t]*){3,})$/
const QUOTE = /^ {0,3}> ?/
const UNDERLINE = /^ {0,3}(?:=+|-+)$/
const MARKER = /^( {0,3}(?:[*+-]|(\d{1,9})[.)]))( +(?=\S)| *$)/
const DEFINITION = /^ {0,3}\[((?:\\.|[^[\]\\])+)\]:[ \t]*<?([^\s<>]+)>?(?:[ \t]+(?:"[^"]*"|'[^']*'|\([^()]*\)))?$/
const COLUMNS = /^ {0,3}\|?[ \t]*:?-+:?[ \t]*(?:\|[ \t]*:?-+:?[ \t]*)*\|?$/
const TASK = /^\[([ xX])\][ \t]+(?=\S)/
/** Deeper than anybody writes. What is nested further is read as words. */
const DEEPEST = 16
/** A formula set apart: between `$$` or between `\[` and `\]`. */
const FORMULA = /^ {0,3}(\$\$|\\\[)/

/** Reads a whole text. With `wiki`, `[[Title]]` is a page. */
export function parse(written: string, wiki = false): Block[] {
  const text = written.replace(/\r\n?/g, '\n')
  const links = new Map<string, string>()
  if (text.includes(']:')) {
    for (const line of text.split('\n')) {
      const found = DEFINITION.exec(line.trimEnd())
      const name = nameOf(found?.[1] ?? '')
      if (found?.[2] && !links.has(name)) links.set(name, unescaped(found[2]))
    }
  }
  return readBlocks(text, { links, wiki }, 0, true)
}

const isBlank = (line: string): boolean => line.trim() === ''

/** Tabs at the start are as wide as they look. */
function widened(line: string): string {
  if (!/^ *\t/.test(line)) return line
  let width = 0
  let at = 0
  for (; line[at] === ' ' || line[at] === '\t'; at++) width += line[at] === '\t' ? 4 - (width % 4) : 1
  return ' '.repeat(width) + line.slice(at)
}

/** Whether a line under a paragraph begins something else. */
function interrupts(line: string): boolean {
  if (HEADING.test(line) || QUOTE.test(line) || FENCE.test(line) || RULE.test(line)) return true
  if (line.trim() === '$$' || line.trim() === '\\[') return true
  const marker = MARKER.exec(line)
  // An empty one, or a number in the middle of a sentence, begins no list.
  return marker !== null && marker[3] !== '' && (marker[2] === undefined || marker[2] === '1')
}

function readBlocks(text: string, known: Known, depth: number, loose: boolean): Block[] {
  if (text === '') return []
  const ended = text.endsWith('\n')
  const written = (ended ? text.slice(0, -1) : text).split('\n')
  const lines = written.map((line) => widened(line.trimEnd()))
  const blocks: Block[] = []
  let at = 0

  const line = (index: number): string => lines[index] ?? ''
  const inline = (words: string): Inline[] => readInline(words, known)
  const raw = (end: number): string => written.slice(at, end).join('\n') + (end < written.length || ended ? '\n' : '')

  function isTable(index: number): boolean {
    const columns = line(index + 1)
    if (!/[:|]/.test(columns) || !COLUMNS.test(columns) || isBlank(line(index)) || line(index).startsWith('    ')) return false
    return cellsOf(line(index)).length === cellsOf(columns).length
  }

  /** Past the last line that is part of the same words. */
  function wordsEnd(): number {
    let end = at + 1
    while (end < lines.length && !isBlank(line(end)) && !interrupts(line(end)) && !isTable(end) && !UNDERLINE.test(line(end))) end++
    return end
  }

  while (at < lines.length) {
    const first = line(at)
    const fence = FENCE.exec(first)
    const heading = HEADING.exec(first)
    const marker = depth < DEEPEST ? MARKER.exec(first) : null
    const formula = first.startsWith('    ') ? undefined : readFormula(lines, at)
    let end = at + 1
    if (isBlank(first)) {
      while (end < lines.length && isBlank(line(end))) end++
      blocks.push({ type: 'space', raw: raw(end) })
    } else if (first.startsWith('    ')) {
      while (end < lines.length && (line(end).startsWith('    ') || isBlank(line(end)))) end++
      while (isBlank(line(end - 1))) end--
      const code = lines.slice(at, end).map((one) => one.slice(4))
      blocks.push({ type: 'code', raw: raw(end), text: code.join('\n') })
    } else if (formula) {
      end = formula.end
      blocks.push({ type: 'formula', raw: raw(end), text: formula.text, ...(formula.open && { open: true }) })
    } else if (fence) {
      const mark = fence[1] ?? fence[2] ?? ''
      const closes = (one: string) => {
        const word = one.trim()
        return word.length >= mark.length && word === mark.charAt(0).repeat(word.length) && !one.startsWith('    ')
      }
      while (end < lines.length && !closes(line(end))) end++
      const indent = first.indexOf(mark)
      const code = written.slice(at + 1, end).map((one) => one.slice(Math.min(indent, one.length - one.trimStart().length)))
      const open = end >= lines.length
      end = Math.min(end + 1, lines.length)
      const lang = first.slice(indent + mark.length).trim().split(/\s+/)[0]?.toLowerCase()
      blocks.push({ type: 'code', raw: raw(end), text: code.join('\n'), ...(lang && { lang }), ...(open && { open: true }) })
    } else if (heading) {
      blocks.push({ type: 'heading', raw: raw(end), depth: heading[1]!.length, tokens: inline(withoutClosing(heading[2] ?? '')) })
    } else if (RULE.test(first)) {
      blocks.push({ type: 'hr', raw: raw(end) })
    } else if (depth < DEEPEST && QUOTE.test(first)) {
      const inside: string[] = []
      for (end = at; end < lines.length; end++) {
        const one = line(end)
        // A paragraph goes on in the next line even without its mark.
        const goesOn = QUOTE.test(one) || (!isBlank(one) && !interrupts(one) && isWords(inside.at(-1) ?? ''))
        if (!goesOn) break
        inside.push(one.replace(QUOTE, ''))
      }
      blocks.push({ type: 'blockquote', raw: raw(end), tokens: readBlocks(inside.join('\n'), known, depth + 1, true) })
    } else if (marker) {
      const list = readList(lines, at, known, depth)
      end = list.end
      blocks.push({ type: 'list', raw: raw(end), start: list.start, items: list.items })
    } else if (DEFINITION.test(first)) {
      blocks.push({ type: 'def', raw: raw(end) })
    } else if (isTable(at)) {
      const aligns = cellsOf(line(at + 1)).map(alignOf)
      const row = (one: string): Cell[] => {
        const cells = cellsOf(one)
        return aligns.map((align, index) => ({ align, tokens: inline(cells[index] ?? '') }))
      }
      end = at + 2
      while (end < lines.length && !isBlank(line(end)) && !interrupts(line(end))) end++
      blocks.push({ type: 'table', raw: raw(end), header: row(first), rows: lines.slice(at + 2, end).map(row) })
    } else {
      end = wordsEnd()
      const tokens = inline(
        lines
          .slice(at, end)
          .map((one) => one.trim())
          .join('\n'),
      )
      if (end < lines.length && UNDERLINE.test(line(end))) {
        const level = line(end).includes('=') ? 1 : 2
        end++
        blocks.push({ type: 'heading', raw: raw(end), depth: level, tokens })
      } else {
        blocks.push({ type: loose ? 'paragraph' : 'text', raw: raw(end), tokens })
      }
    }
    at = end
  }
  return blocks
}

/** From its opening line to the line that ends with the closing mark. A mark alone on its line is one still arriving. */
function readFormula(lines: string[], from: number): { text: string; end: number; open: boolean } | undefined {
  const first = lines[from] ?? ''
  const mark = FORMULA.exec(first)?.[1]
  if (!mark) return undefined
  const closer = mark === '$$' ? '$$' : '\\]'
  const start = first.trimStart().slice(mark.length)
  let at = from
  let line = start
  while (!line.endsWith(closer)) {
    if (++at >= lines.length) break
    line = lines[at] ?? ''
  }
  const open = at >= lines.length
  if (open && start !== '') return undefined
  const inside = open ? lines.slice(from + 1) : from === at ? [start.slice(0, -closer.length)] : [start, ...lines.slice(from + 1, at), line.slice(0, -closer.length)]
  return { text: inside.join('\n').trim(), end: Math.min(at + 1, lines.length), open }
}

const isWords = (line: string): boolean => !isBlank(line) && !FENCE.test(line) && !HEADING.test(line) && !RULE.test(line)

/** `## Title ##`: the marks at the end are not part of it. */
function withoutClosing(title: string): string {
  const words = title.trim()
  let end = words.length
  while (words[end - 1] === '#') end--
  return end === 0 || /\s/.test(words.charAt(end - 1)) ? words.slice(0, end).trimEnd() : words
}

function readList(lines: string[], from: number, known: Known, depth: number): { end: number; start: number | undefined; items: Item[] } {
  const first = MARKER.exec(lines[from] ?? '')
  const kind = first?.[1]?.at(-1)
  const texts: string[] = []
  let loose = false
  let at = from
  while (at < lines.length) {
    const line = lines[at] ?? ''
    const marker = MARKER.exec(line)
    if (!marker || marker[1]?.at(-1) !== kind || RULE.test(line)) break
    const bullet = marker[1]?.length ?? 0
    const space = marker[3]?.length ?? 0
    // Further than that, what follows is code with its own spaces.
    const indent = bullet + (space < 1 || space > 4 ? 1 : space)
    const inside = [line.slice(indent)]
    let end = at + 1
    for (; end < lines.length; end++) {
      const next = lines[end] ?? ''
      if (isBlank(next)) {
        // A mark with nothing after it takes nothing from below a gap.
        if (inside.length === 1 && isBlank(inside[0] ?? '')) break
        inside.push('')
      } else if (next.startsWith(' '.repeat(indent))) {
        inside.push(next.slice(indent))
      } else {
        const goesOn = isWords(inside.at(-1) ?? '') && !MARKER.test(next) && isWords(next) && !QUOTE.test(next)
        if (!goesOn) break
        inside.push(next.trimStart())
      }
    }
    let kept = inside.length
    while (kept > 1 && isBlank(inside[kept - 1] ?? '')) kept--
    texts.push(inside.slice(0, kept).join('\n'))
    const after = MARKER.exec(lines[end] ?? '')
    const another = after?.[1]?.at(-1) === kind && !RULE.test(lines[end] ?? '')
    const gap = at + kept < end
    at += kept
    if (!another) break
    loose ||= gap
    at = end
  }
  const read = texts.map((text) => {
    const task = TASK.exec(text)
    const words = task ? text.slice(task[0].length) : text
    return { task: task !== null, checked: task !== null && task[1] !== ' ', text: words, tokens: readBlocks(words, known, depth + 1, false) }
  })
  loose ||= read.some((item) => item.tokens.some((block) => block.type === 'space'))
  const items = loose ? read.map((item) => ({ ...item, tokens: item.tokens.map(asParagraph) })) : read
  return { end: at, start: first?.[2] === undefined ? undefined : Number(first[2]), items }
}

const asParagraph = (block: Block): Block => (block.type === 'text' ? { ...block, type: 'paragraph' } : block)

function cellsOf(line: string): string[] {
  const row = line.trim()
  const cells: string[] = []
  let cell = ''
  for (let at = row.startsWith('|') ? 1 : 0; at < row.length; at++) {
    const letter = row.charAt(at)
    if (letter === '\\' && row[at + 1] === '|') {
      cell += '|'
      at++
    } else if (letter === '|') {
      cells.push(cell.trim())
      cell = ''
    } else {
      cell += letter
    }
  }
  if (cell.trim() !== '' || !row.endsWith('|')) cells.push(cell.trim())
  return cells
}

function alignOf(column: string): Cell['align'] {
  const [left, right] = [column.startsWith(':'), column.endsWith(':')]
  return left && right ? 'center' : right ? 'right' : left ? 'left' : undefined
}
