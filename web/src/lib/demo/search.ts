/** The search of the made-up server: the same rules as the real one, over what is in the page. */
import type { Conversation, Found } from '../protocol'

const MOST = 30
const AROUND = 60

/** One letter for one letter, so that places found in it are places in the text. */
export const plain = (text: string): string =>
  Array.from(text, (letter) => letter.normalize('NFD').charAt(0).toLowerCase()).join('')

/** Where a word of the text begins with `word`, or is exactly it. */
function placeOf(text: string, word: string, whole: boolean): number {
  const edge = String.raw`[^\p{L}\p{N}]`
  const escaped = word.replace(/[.*+?^${}()|[\]\\]/g, String.raw`\$&`)
  const end = whole ? `(?=$|${edge})` : ''
  return new RegExp(`(?<=^|${edge})${escaped}${end}`, 'u').exec(text)?.index ?? -1
}

export function searchIn(conversations: (Conversation & { projectId: string })[], text: string): Found[] {
  const words = plain(text).split(/\s+/).filter(Boolean)
  const found: Found[] = []
  if (words.length === 0) return found
  for (const { id: conversationId, projectId, title, messages } of conversations) {
    for (const { id: messageId, agentId, at, text: written } of messages) {
      const letters = Array.from(written)
      const read = plain(written)
      const places = words.map((word, index) => placeOf(read, word, index < words.length - 1))
      if (places.includes(-1)) continue
      const start = Math.min(...places)
      const length = /^[\p{L}\p{N}]*/u.exec(read.slice(start))?.[0].length ?? 0
      const from = Math.max(0, start - AROUND)
      found.push({
        conversationId,
        projectId,
        title,
        messageId,
        agentId,
        at,
        before: (from > 0 ? '…' : '') + letters.slice(from, start).join(''),
        match: letters.slice(start, start + length).join(''),
        after: letters.slice(start + length, start + length + AROUND).join(''),
      })
    }
  }
  return found.sort((a, b) => b.at - a.at).slice(0, MOST)
}
