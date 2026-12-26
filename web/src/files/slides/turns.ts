const NEXT = ['ArrowRight', 'ArrowDown', 'PageDown', ' ']
const PREVIOUS = ['ArrowLeft', 'ArrowUp', 'PageUp', 'Backspace']

/** The slide a key leads to, counted from 0; nothing for a key that turns no page. */
export function turned(key: string, at: number, total: number): number | undefined {
  const to = NEXT.includes(key) ? at + 1 : PREVIOUS.includes(key) ? at - 1 : key === 'Home' ? 0 : key === 'End' ? total - 1 : undefined
  return to === undefined ? undefined : Math.min(total - 1, Math.max(0, to))
}
