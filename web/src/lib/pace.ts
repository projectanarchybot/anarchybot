/** The least shown at each drawing, and in how many drawings what piles up is let out. */
const LEAST = 8
const DRAWINGS = 6

/**
 * How much of what arrived to draw now, so that words come at a steady pace and none waits long.
 * It ends between words, and never in the middle of a link, of code in a line, or of a line of a
 * table or of a fence, which would show as their marks. `line` is the unfinished line already shown.
 */
export function portion(line: string, waiting: string): number {
  const least = Math.max(LEAST, Math.ceil(waiting.length / DRAWINGS))
  if (least >= waiting.length) return waiting.length
  const space = /\s/g
  space.lastIndex = least
  const end = space.exec(waiting)?.index
  if (end === undefined) return waiting.length
  const shown = line + waiting.slice(0, end)
  const current = shown.slice(shown.lastIndexOf('\n') + 1)
  if (/^\s*(\||```)/.test(current)) return through(waiting, '\n', end)
  if (current.split('`').length % 2 === 0) return through(waiting, '`', end)
  if (current.lastIndexOf('[') > current.lastIndexOf(')')) return through(waiting, ')', end)
  return end
}

/** Up to the next `mark`, with it; all of it when it did not arrive yet. */
function through(text: string, mark: string, from: number): number {
  const at = text.indexOf(mark, from)
  return at < 0 ? text.length : at + 1
}

/** Splits the end of a text into the pieces of these lengths, the oldest first, after what was there. */
export function newest<Piece extends { length: number }>(text: string, pieces: Piece[]): { head: string; pieces: (Piece & { text: string })[] } {
  let end = text.length
  const cut: (Piece & { text: string })[] = []
  for (let i = pieces.length - 1; i >= 0 && end > 0; i--) {
    const piece = pieces[i]!
    const start = Math.max(0, end - piece.length)
    cut.unshift({ ...piece, text: text.slice(start, end) })
    end = start
  }
  return { head: text.slice(0, end), pieces: cut }
}
