import { decodeEntities } from './markdown'
import type { Block, Cell, Item } from './markdown-blocks'
import type { Inline } from './markdown-inline'

// What an answer says, without the marks: for who pastes it where marks are not read.

/** An address goes beside the words that led to it, unless the words are the address. */
export function inlineText(tokens: Inline[]): string {
  return tokens
    .map((token) => {
      if (token.type === 'br') return '\n'
      if (token.type === 'wiki') return token.title
      if (token.type === 'text') return decodeEntities(token.text)
      if (token.type === 'link') {
        const words = inlineText(token.tokens)
        return token.href.endsWith(words) ? words : `${words} (${token.href})`
      }
      return 'tokens' in token ? inlineText(token.tokens) : token.text
    })
    .join('')
}

/** Cells apart by tabs, which a sheet of numbers takes as they are. */
export const tableText = (header: Cell[], rows: Cell[][]): string =>
  [header, ...rows].map((row) => row.map((cell) => inlineText(cell.tokens)).join('\t')).join('\n')

/** What comes under the first line of an item, or of a quote, keeps under it. */
const indented = (text: string, first: string, rest: string): string =>
  text
    .split('\n')
    .map((line, at) => (at === 0 ? first : rest) + line)
    .join('\n')

function itemText(item: Item, mark: string): string {
  const box = item.task ? `[${item.checked ? 'x' : ' '}] ` : ''
  return indented(box + blocksText(item.tokens, '\n'), mark, ' '.repeat(mark.length))
}

function blockText(block: Block): string {
  switch (block.type) {
    case 'paragraph':
    case 'text':
    case 'heading':
      return inlineText(block.tokens)
    case 'code':
      return block.text
    case 'hr':
      return '---'
    case 'list':
      return block.items.map((item, at) => itemText(item, block.start === undefined ? '- ' : `${block.start + at}. `)).join('\n')
    case 'blockquote':
      return indented(blocksText(block.tokens), '> ', '> ')
    case 'table':
      return tableText(block.header, block.rows)
    default:
      return ''
  }
}

export const blocksText = (blocks: Block[], between = '\n\n'): string => blocks.map(blockText).filter(Boolean).join(between)
