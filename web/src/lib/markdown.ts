import { Lexer, type Token } from 'marked'

/** A link definition may appear after the text that uses it, so only the whole text resolves it. */
const HAS_DEFINITION = /^ {0,3}\[[^\]]+\]:/m

/**
 * Markdown that arrives in pieces. Everything before the last block can no longer change, so each
 * new piece only parses the last block again, whatever the size of the answer.
 */
export class MarkdownStream {
  settled: Token[] = []
  /** Blocks that may still change. */
  tail: Token[] = []
  #settledText = ''
  #tailText = ''

  get text(): string {
    return this.#settledText + this.#tailText
  }

  push(piece: string): void {
    // The parser drops carriage returns, which would shift where each block ends.
    this.#tailText += piece.replaceAll('\r', '')
    const tokens = parse(this.#tailText)
    let last = tokens.length - 1
    while (last > 0 && tokens[last]?.type === 'space') last--
    if (last > 0) {
      const done = tokens.slice(0, last)
      const length = done.reduce((sum, token) => sum + token.raw.length, 0)
      this.#settledText += this.#tailText.slice(0, length)
      this.#tailText = this.#tailText.slice(length)
      this.settled = [...this.settled, ...done]
    }
    this.tail = last > 0 ? tokens.slice(last) : tokens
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

function parse(text: string): Token[] {
  return new Lexer({ gfm: true, breaks: true }).lex(text)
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

const PAGE_LINK = /^\[\[([^[\]\n]+)\]\]/

/** A page of the memory, where `[[Title]]` is a link to the page of that title. */
export function parsePage(text: string): Token[] {
  return new Lexer({
    gfm: true,
    breaks: true,
    extensions: {
      renderers: {},
      childTokens: {},
      startInline: [(source) => source.indexOf('[[')],
      inline: [
        (source) => {
          const link = PAGE_LINK.exec(source)
          return link ? { type: 'wiki', raw: link[0], title: link[1]?.trim() ?? '' } : undefined
        },
      ],
    },
  }).lex(text)
}
