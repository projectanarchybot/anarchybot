/** The pieces of answers that the message being written is about. */
import type { ConversationView } from '../lib/conversation.svelte'

/** The server takes no more than this in one message. */
const MOST = 10
/** How much of a message stands for the whole of it. */
const EXCERPT = 80

/** The words of a message as they are on screen, without what is around them. */
const wordsOf = (row: HTMLElement): HTMLElement | null => row.querySelector('.markdown')

/** Its sentences, the lines of a list and the cells of a table, each to be chosen alone. */
export function piecesOf(row: HTMLElement): string[] {
  const lines = (wordsOf(row)?.innerText ?? '').split(/[\n\t]+/)
  return [...new Set(lines.flatMap((line) => line.split(/(?<=[.!?…])\s+/)).map((piece) => piece.trim()))].filter(Boolean)
}

export const excerpt = (row: HTMLElement): string => (piecesOf(row)[0] ?? '').slice(0, EXCERPT)

/** What of this message is selected on screen, or nothing. */
export function selectedIn(row: HTMLElement): string {
  const selection = getSelection()
  const words = wordsOf(row)
  if (!selection || selection.isCollapsed || !words?.contains(selection.anchorNode) || !words.contains(selection.focusNode)) return ''
  return selection.toString().trim()
}

export function quote(conversation: ConversationView, messageId: string, piece: string): void {
  if (piece === '' || conversation.quoting.some((one) => one.messageId === messageId && one.piece === piece)) return
  conversation.quoting = [...conversation.quoting, { messageId, piece }].slice(-MOST)
}
