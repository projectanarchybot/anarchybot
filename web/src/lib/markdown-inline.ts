/** What an answer is made of inside a line: words, and the marks around them. */
export type Inline =
  | { type: 'text' | 'escape' | 'codespan' | 'formula'; text: string }
  | { type: 'strong' | 'em' | 'del'; tokens: Inline[] }
  | { type: 'link'; href: string; tokens: Inline[] }
  | { type: 'image'; href: string; text: string }
  | { type: 'wiki'; title: string }
  | { type: 'br' }

/** What is known of the whole text while its lines are read. */
export type Known = {
  /** The addresses given apart, by the name in the brackets. */
  links: Map<string, string>
  /** `[[Title]]` is a page. */
  wiki: boolean
}

/** Marks in a row that may open or close an emphasis. `size` is how many there were. */
type Run = { type: 'run'; sign: string; count: number; size: number; opens: boolean; closes: boolean }
type Piece = Inline | Run
/** Something read at a place, and how many letters it took. */
type Taken = [Inline, number]

const TAKES = /[\\`*_~[!<\n@$]|https?:\/\/|www\./gi
const ESCAPED = /[!-/:-@[-`{-~]/
const LETTER = /[\p{L}\p{N}_]/u
const PUNCTUATION = /[\p{P}\p{S}]/u
const ADDRESS_IN_ANGLES = /<(?:([a-z][a-z\d+.-]{1,31}:[^\s<>]*)|([\w.+-]+@[\w.-]+))>/iy
const TAG = /<(?:\/?[a-z][^<>]*|!--[^<>]*--)>/iy
const WEB = /(?:https?:\/\/|www\.)[^\s<]+/iy
const DOMAIN = /@[a-z\d-]+(?:\.[a-z\d-]*[a-z\d])+/iy
const WIKI = /\[\[([^[\]\n]+)\]\]/y
const TARGET = /\(\s*(?:<([^<>\n]*)>|((?:\\.|[^\s()\\]|\((?:\\.|[^\s()\\])*\))*))(?:\s+(?:"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|\((?:\\.|[^)\\])*\)))?\s*\)/y
const NAME = /\[([^[\]]*)\]/y

/** Two names are the same whatever their letters and spaces. */
export const nameOf = (label: string): string => label.trim().replace(/\s+/g, ' ').toLowerCase()

export const unescaped = (text: string): string => text.replace(/\\([!-/:-@[-`{-~])/g, '$1')

function matchAt(pattern: RegExp, text: string, at: number): RegExpExecArray | null {
  pattern.lastIndex = at
  return pattern.exec(text)
}

/** Reads the marks of a piece of text. Each letter is looked at a fixed number of times, whatever is written. */
export function readInline(text: string, known: Known, inLink = false): Inline[] {
  const pieces: Piece[] = []
  const { codes, brackets } = pairsOf(text)
  /** Where the words not yet put begin. */
  let from = 0
  let at = 0

  function put(piece: Piece, length: number) {
    if (at > from) pieces.push({ type: 'text', text: text.slice(from, at) })
    pieces.push(piece)
    at += length
    from = at
  }

  // Looked for once from each place on, so that many marks without a pair cost no more.
  const closers = { '\\)': -2, $$: -2 }
  function formula(closer: keyof typeof closers, at: number): Taken | undefined {
    if (closers[closer] !== -1 && closers[closer] < at + 2) closers[closer] = text.indexOf(closer, at + 2)
    const end = closers[closer]
    const inside = end < 0 ? '' : text.slice(at + 2, end).trim()
    return inside === '' || inside.includes('\n') ? undefined : [{ type: 'formula', text: inside }, end + 2 - at]
  }

  const takes = new RegExp(TAKES)
  for (;;) {
    const found = matchAt(takes, text, at)
    if (!found) break
    at = found.index
    const mark = found[0]
    if (mark === '@') {
      const start = inLink ? at : nameStart(text, from, at)
      const domain = start < at ? matchAt(DOMAIN, text, at) : null
      if (!domain) {
        at++
        continue
      }
      const address = text.slice(start, at) + domain[0]
      at = start
      put({ type: 'link', href: `mailto:${address}`, tokens: [{ type: 'text', text: address }] }, address.length)
    } else if (mark === '*' || mark === '_' || mark === '~') {
      const run = runAt(text, at)
      if (run.opens || run.closes) put(run, run.count)
      else at += run.count
    } else {
      const taken =
        mark === '$'
          ? text[at + 1] === '$' ? formula('$$', at) : undefined
          : mark === '\\'
          ? (text[at + 1] === '(' ? formula('\\)', at) : undefined) ?? escaped(text, at)
          : mark === '\n'
            ? ([{ type: 'br' }, 1] satisfies Taken)
            : mark === '`'
              ? code(text, at, codes)
              : mark === '<'
                ? angled(text, at)
                : mark === '[' || mark === '!'
                  ? link(text, at, brackets, known, inLink)
                  : inLink || (at > 0 && LETTER.test(text.charAt(at - 1)))
                    ? undefined
                    : web(text, at)
      if (taken) put(...taken)
      else at += mark === '`' ? runLength(text, at) : mark.length
    }
  }
  at = text.length
  if (at > from) pieces.push({ type: 'text', text: text.slice(from) })
  return emphasized(pieces)
}

/** Where each code and each bracket ends, by where it begins. */
function pairsOf(text: string): { codes: Map<number, number>; brackets: Map<number, number> } {
  const codes = new Map<number, number>()
  const brackets = new Map<number, number>()
  if (text.includes('`')) {
    const next = new Map<number, number>()
    for (const run of [...text.matchAll(/`+/g)].reverse()) {
      const end = next.get(run[0].length)
      if (end !== undefined) codes.set(run.index, end)
      next.set(run[0].length, run.index)
    }
  }
  if (text.includes('[')) {
    const open: number[] = []
    for (let at = 0; at < text.length; at++) {
      const letter = text[at]
      if (letter === '\\') at++
      else if (letter === '`') at = (codes.get(at) ?? at) + runLength(text, at) - 1
      else if (letter === '[') open.push(at)
      else if (letter === ']') {
        const start = open.pop()
        if (start !== undefined) brackets.set(start, at)
      }
    }
  }
  return { codes, brackets }
}

function runLength(text: string, at: number): number {
  let end = at + 1
  while (text[end] === text[at]) end++
  return end - at
}

function escaped(text: string, at: number): Taken | undefined {
  const next = text.charAt(at + 1)
  if (next === '\n') return [{ type: 'br' }, 2]
  return ESCAPED.test(next) ? [{ type: 'escape', text: next }, 2] : undefined
}

function code(text: string, at: number, codes: Map<number, number>): Taken | undefined {
  const end = codes.get(at)
  if (end === undefined) return undefined
  const marks = runLength(text, at)
  const inside = text.slice(at + marks, end).replaceAll('\n', ' ')
  // A space at each side lets it begin or end with the mark itself.
  const padded = inside.startsWith(' ') && inside.endsWith(' ') && inside.trim() !== ''
  return [{ type: 'codespan', text: padded ? inside.slice(1, -1) : inside }, end + marks - at]
}

/** An address between angles. A tag is only words: nothing an agent writes becomes HTML. */
function angled(text: string, at: number): Taken | undefined {
  const address = matchAt(ADDRESS_IN_ANGLES, text, at)
  if (address) {
    const shown = address[1] ?? address[2] ?? ''
    return [{ type: 'link', href: address[1] ?? `mailto:${shown}`, tokens: [{ type: 'escape', text: shown }] }, address[0].length]
  }
  const tag = matchAt(TAG, text, at)
  return tag ? [{ type: 'escape', text: tag[0] }, tag[0].length] : undefined
}

function link(text: string, at: number, brackets: Map<number, number>, known: Known, inLink: boolean): Taken | undefined {
  const image = text[at] === '!'
  const open = image ? at + 1 : at
  const page = known.wiki && !image ? matchAt(WIKI, text, at) : null
  if (page) return [{ type: 'wiki', title: page[1]?.trim() ?? '' }, page[0].length]
  const close = brackets.get(open)
  if (close === undefined || (inLink && !image)) return undefined
  const label = text.slice(open + 1, close)

  let end = close + 1
  let href: string | undefined
  const target = matchAt(TARGET, text, end)
  if (target) {
    href = unescaped(target[1] ?? target[2] ?? '')
    end += target[0].length
  } else {
    const name = matchAt(NAME, text, end)
    href = known.links.get(nameOf(name?.[1] || label))
    end += name?.[0].length ?? 0
  }
  if (href === undefined) return undefined
  return [image ? { type: 'image', href, text: unescaped(label) } : { type: 'link', href, tokens: readInline(label, known, true) }, end - at]
}

/** A bare address. What ends the sentence it is in is not part of it. */
function web(text: string, at: number): Taken | undefined {
  const found = matchAt(WEB, text, at)?.[0]
  if (!found) return undefined
  let end = found.length
  // Closed without being opened inside it: the bracket is around the address.
  let extra = found.split(')').length - found.split('(').length
  for (; end > 0; end--) {
    const last = found.charAt(end - 1)
    if (last === ')' && extra > 0) extra--
    else if (!'?!.,:;*_~\'"'.includes(last)) break
  }
  const address = found.slice(0, end)
  if (/^(?:https?:\/*|www\.?)$/i.test(address)) return undefined
  return [{ type: 'link', href: /^www/i.test(address) ? `http://${address}` : address, tokens: [{ type: 'escape', text: address }] }, end]
}

function nameStart(text: string, from: number, at: number): number {
  let start = at
  while (start > from && /[\w.+-]/.test(text.charAt(start - 1))) start--
  while (start < at && !/[a-z\d]/i.test(text.charAt(start))) start++
  return start
}

function runAt(text: string, at: number): Run {
  const sign = text.charAt(at)
  const count = runLength(text, at)
  const before = [...text.slice(Math.max(0, at - 2), at)].pop() ?? ' '
  const after = [...text.slice(at + count, at + count + 2)][0] ?? ' '
  const [spaceBefore, spaceAfter] = [/\s/.test(before), /\s/.test(after)]
  const [markBefore, markAfter] = [PUNCTUATION.test(before), PUNCTUATION.test(after)]
  const left = !spaceAfter && (!markAfter || spaceBefore || markBefore)
  const right = !spaceBefore && (!markBefore || spaceAfter || markAfter)
  // Inside a word, as in `nome_do_arquivo`, it is a letter as any other.
  const inWords = sign === '_'
  const worth = sign !== '~' || count <= 2
  return {
    type: 'run',
    sign,
    count,
    size: count,
    opens: worth && left && (!inWords || !right || markBefore),
    closes: worth && right && (!inWords || !left || markAfter),
  }
}

function pairs(opener: Piece | undefined, closer: Run): boolean {
  if (opener?.type !== 'run' || opener.sign !== closer.sign || !opener.opens) return false
  if (opener.sign === '~') return opener.count === closer.count
  // `*a**b*` is one emphasis with two marks inside, not two that cross.
  const crossed = (opener.closes || closer.opens) && (opener.size + closer.size) % 3 === 0
  return !crossed || (opener.size % 3 === 0 && closer.size % 3 === 0)
}

/** Pairs the marks, the innermost first. Those without a pair are words. */
function emphasized(pieces: Piece[]): Inline[] {
  const read: Piece[] = []
  /** Under this place there is nothing for a closing like this one: it was already looked for. */
  const searched = new Map<string, number>()
  for (const piece of pieces) {
    while (piece.type === 'run' && piece.closes && piece.count > 0) {
      const kind = `${piece.sign}${piece.opens}${piece.sign === '~' ? piece.count : piece.size % 3}`
      const floor = searched.get(kind) ?? 0
      let from = read.length - 1
      while (from >= floor && !pairs(read[from], piece)) from--
      const opener = read[from]
      if (from < floor || opener?.type !== 'run') {
        searched.set(kind, read.length)
        break
      }
      const marks = opener.sign === '~' ? piece.count : Math.min(opener.count, piece.count, 2)
      const type = opener.sign === '~' ? 'del' : marks === 2 ? 'strong' : 'em'
      const tokens = settled(read.splice(from + 1))
      opener.count -= marks
      piece.count -= marks
      if (opener.count === 0) read.pop()
      for (const [one, place] of searched) searched.set(one, Math.min(place, read.length))
      read.push({ type, tokens })
    }
    if (piece.type !== 'run' || piece.count > 0) read.push(piece)
  }
  return settled(read)
}

/** The marks left become words, joined to the ones beside them. */
function settled(pieces: Piece[]): Inline[] {
  const tokens: Inline[] = []
  for (const piece of pieces) {
    const token: Inline = piece.type === 'run' ? { type: 'text', text: piece.sign.repeat(piece.count) } : piece
    const last = tokens.at(-1)
    if (token.type === 'text' && last?.type === 'text') tokens[tokens.length - 1] = { type: 'text', text: last.text + token.text }
    else tokens.push(token)
  }
  return tokens
}
