/** When an answer is too long to be shown whole, and what of it is shown first. Measured in lines. */
import type { Token, Tokens } from 'marked'

/** Characters in a line of the column of the conversation, more or less. */
const LINE = 72
/** Lines of text that fill a screen. */
const SCREEN = 30
/** An answer taller than about two screens is folded. */
const TOO_TALL = 2 * SCREEN
/** Lines of the beginning that stays in sight. */
const SHOWN = 8

export type Folded = { head: Token[]; rest: Token[]; pages: number }

const lines = (text: string): number =>
  text.trimEnd().split('\n').reduce((sum, line) => sum + Math.max(1, Math.ceil(line.length / LINE)), 0)

const height = (token: Token): number => (token.type === 'space' ? 0 : lines(token.raw))

const tall = (tokens: Token[]): number => tokens.reduce((sum, token) => sum + height(token), 0)

/** How many of the parts, by their lines, fit in what is shown; never less than one. */
function fitting(parts: number[]): number {
  let used = 0
  const over = parts.findIndex((part) => (used += part) > SHOWN)
  return Math.max(1, over < 0 ? parts.length : over)
}

/** One block taller than a screen is cut between its items, its rows or its lines. */
function cut(block: Token): Token[] {
  if (lines(block.raw) <= SCREEN) return [block]
  if (block.type === 'list') {
    const list = block as Tokens.List
    const at = fitting(list.items.map((item) => lines(item.raw)))
    const start = typeof list.start === 'number' ? list.start + at : list.start
    return [
      { ...list, items: list.items.slice(0, at) },
      { ...list, start, items: list.items.slice(at) },
    ]
  }
  if (block.type === 'table') {
    const table = block as Tokens.Table
    return [
      { ...table, rows: table.rows.slice(0, SHOWN) },
      { ...table, rows: table.rows.slice(SHOWN) },
    ]
  }
  if (block.type === 'code') {
    const code = block as Tokens.Code
    const all = code.text.split('\n')
    const at = fitting(all.map(lines))
    return [
      { ...code, raw: all.slice(0, at).join('\n'), text: all.slice(0, at).join('\n') },
      { ...code, raw: all.slice(at).join('\n'), text: all.slice(at).join('\n') },
    ]
  }
  return [block]
}

/** Nothing for an answer that is shown whole. */
export function folded(blocks: Token[]): Folded | undefined {
  if (tall(blocks) <= TOO_TALL) return
  const [first, ...others] = blocks
  if (!first) return
  const parts = [...cut(first), ...others]
  const at = fitting(parts.map(height))
  const rest = parts.slice(at)
  const left = tall(rest)
  if (left === 0) return
  return { head: parts.slice(0, at), rest, pages: Math.max(1, Math.round(left / SCREEN)) }
}
