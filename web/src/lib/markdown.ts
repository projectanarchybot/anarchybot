import { parse, type Block } from './markdown-blocks'

/** A link definition may appear after the text that uses it, so only the whole text resolves it. */
const HAS_DEFINITION = /^ {0,3}\[[^\]]+\]:/m

/**
 * Markdown that arrives in pieces. Everything before the last block can no longer change, so each
 * new piece only parses the last block again, whatever the size of the answer.
 */
export class MarkdownStream {
  settled: Block[] = []
  /** Blocks that may still change. */
  tail: Block[] = []
  #settledText = ''
  #tailText = ''

  get text(): string {
    return this.#settledText + this.#tailText
  }

  push(piece: string): void {
    // The parser drops carriage returns, which would shift where each block ends.
    this.#tailText += piece.replaceAll('\r', '')
    const blocks = parse(this.#tailText)
    const before = (index: number) => blocks.slice(0, index).findLastIndex((block) => block.type !== 'space')
    let last = before(blocks.length)
    // A line still arriving may yet turn out to go on with what is above: `#` can become `#1`, and
    // the second line of a table can become words.
    if (/^.*\n?.+$/.test(blocks[last]?.raw ?? '')) last = before(last)
    if (last > 0) {
      const done = blocks.slice(0, last)
      const length = done.reduce((sum, block) => sum + block.raw.length, 0)
      this.#settledText += this.#tailText.slice(0, length)
      this.#tailText = this.#tailText.slice(length)
      this.settled = [...this.settled, ...done]
    }
    this.tail = last > 0 ? blocks.slice(last) : blocks
  }

  close(): void {
    const whole = HAS_DEFINITION.test(this.text)
    if (whole) {
      this.settled = parse(this.text)
    } else {
      this.settled = [...this.settled, ...this.tail]
    }
    this.#settledText = this.text
    this.#tailText = ''
    this.tail = []
  }
}

/** Agents read untrusted text, so only addresses that open a page or an e-mail become links. */
export function safeHref(href: string): string | undefined {
  try {
    const { protocol } = new URL(href)
    return protocol === 'https:' || protocol === 'http:' || protocol === 'mailto:' ? href : undefined
  } catch {
    return undefined
  }
}

const NAMED: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: '\u00a0' }

/** The parser leaves entities as written, counting on HTML to read them. We write text, so we read them here. */
export function decodeEntities(text: string): string {
  if (!text.includes('&')) return text
  return text.replace(/&(?:(\w+)|#(\d{1,7})|#[xX]([\da-fA-F]{1,6}));/g, (whole, name?: string, dec?: string, hex?: string) => {
    if (name) return NAMED[name] ?? whole
    const code = dec ? Number.parseInt(dec, 10) : Number.parseInt(hex ?? '', 16)
    return code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : whole
  })
}

/** A page of the memory, where `[[Title]]` is a link to the page of that title. */
export const parsePage = (text: string): Block[] => parse(text, true)
