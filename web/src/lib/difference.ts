/** What changed between two texts, line by line, as the list of changes of a file is shown. */
import type { DiffLine } from './protocol'

/** Past this many pairs of lines the middle is shown as taken out and put in, without looking for what stayed. */
const MOST_PAIRS = 4_000_000

export function difference(before: string, after: string): DiffLine[] {
  const old = before.split('\n')
  const next = after.split('\n')
  let start = 0
  while (start < old.length && start < next.length && old[start] === next[start]) start++
  let end = 0
  while (end < old.length - start && end < next.length - start && old[old.length - 1 - end] === next[next.length - 1 - end]) end++

  const gone = old.slice(start, old.length - end)
  const come = next.slice(start, next.length - end)
  const rows = gone.length + 1
  const columns = come.length + 1
  // How long the common part of what is left of each side is.
  const common = rows * columns <= MOST_PAIRS ? new Uint32Array(rows * columns) : undefined
  const shared = (i: number, j: number): number => common?.[i * columns + j] ?? 0
  if (common) {
    for (let i = gone.length - 1; i >= 0; i--) {
      for (let j = come.length - 1; j >= 0; j--) {
        common[i * columns + j] = gone[i] === come[j] ? shared(i + 1, j + 1) + 1 : Math.max(shared(i + 1, j), shared(i, j + 1))
      }
    }
  }

  const lines: DiffLine[] = []
  let kept = 0
  const same = (text: string) => lines.push({ number: ++kept, kind: 'same', text })
  old.slice(0, start).forEach(same)
  let i = 0
  let j = 0
  while (i < gone.length || j < come.length) {
    if (common && i < gone.length && j < come.length && gone[i] === come[j]) {
      same(gone[i] ?? '')
      i++
      j++
    } else if (i < gone.length && (j === come.length || !common || shared(i + 1, j) >= shared(i, j + 1))) {
      lines.push({ number: start + i + 1, kind: 'removed', text: gone[i++] ?? '' })
    } else {
      lines.push({ number: ++kept, kind: 'added', text: come[j++] ?? '' })
    }
  }
  old.slice(old.length - end).forEach(same)
  return lines
}
