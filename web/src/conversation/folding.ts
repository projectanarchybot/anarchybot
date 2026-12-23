/** When an answer is too long to be shown whole, and what of it is shown first. Measured in lines. */
import type { Block } from '../lib/markdown-blocks'

/** Characters in a line of the column of the conversation, more or less. */
const LINE = 72
/** Lines of text that fill a screen. */
const SCREEN = 30
/** An answer taller than about two screens is folded. */
const TOO_TALL = 2 * SCREEN
/** Lines of the beginning that stays in sight. */
const SHOWN = 8

export type Folded = { head: Block[]; rest: Block[]; pages: number }

const lines = (text: string): number =>
  text.trimEnd().split('\n').reduce((sum, line) => sum + Math.max(1, Math.ceil(line.length / LINE)), 0)

const height = (block: Block): number => (block.type === 'space' ? 0 : lines(block.raw))

const tall = (blocks: Block[]): number => blocks.reduce((sum, block) => sum + height(block), 0)

/** How many of the parts, by their lines, fit in what is shown; never less than one. */
function fitting(parts: number[]): number {
  let used = 0
  const over = parts.findIndex((part) => (used += part) > SHOWN)
  return Math.max(1, over < 0 ? parts.length : over)
}

/** One block taller than a screen is cut between its items, its rows or its lines. */
function cut(block: Block): Block[] {
  if (lines(block.raw) <= SCREEN) return [block]
  if (block.type === 'list') {
    const at = fitting(block.items.map((item) => lines(item.text)))
    const start = block.start === undefined ? undefined : block.start + at
    return [
      { ...block, items: block.items.slice(0, at) },
      { ...block, start, items: block.items.slice(at) },
    ]
  }
  if (block.type === 'table') {
    return [
      { ...block, rows: block.rows.slice(0, SHOWN) },
      { ...block, rows: block.rows.slice(SHOWN) },
    ]
  }
  if (block.type === 'code') {
    const all = block.text.split('\n')
    const at = fitting(all.map(lines))
    return [
      { ...block, raw: all.slice(0, at).join('\n'), text: all.slice(0, at).join('\n') },
      { ...block, raw: all.slice(at).join('\n'), text: all.slice(at).join('\n') },
    ]
  }
  return [block]
}

/** Nothing for an answer that is shown whole. */
export function folded(blocks: Block[]): Folded | undefined {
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
