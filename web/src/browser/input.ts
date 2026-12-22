import type { BrowserInput } from '../lib/protocol'

type Modified = { altKey: boolean; ctrlKey: boolean; metaKey: boolean; shiftKey: boolean }

/** As the protocol of the browser counts them. */
export const modifiersOf = ({ altKey, ctrlKey, metaKey, shiftKey }: Modified): number =>
  (altKey ? 1 : 0) | (ctrlKey ? 2 : 0) | (metaKey ? 4 : 0) | (shiftKey ? 8 : 0)

const BUTTONS = ['left', 'middle', 'right'] as const

/** Where on the page a place of the picture is: `scale` is the size of the picture over that of the page. */
type Placed = { x: number; y: number; scale: number }

export function mouseInput(kind: 'move' | 'down' | 'up', event: MouseEvent, { x, y, scale }: Placed): BrowserInput {
  const pressing = kind !== 'move' || event.buttons !== 0
  return {
    type: 'mouse',
    kind,
    x: x / scale,
    y: y / scale,
    button: pressing ? (BUTTONS[event.button] ?? 'none') : 'none',
    count: event.detail,
    modifiers: modifiersOf(event),
  }
}

export function keyInput(down: boolean, event: KeyboardEvent): BrowserInput {
  const { key, code, keyCode } = event
  return { type: 'key', down, key, code, keyCode, modifiers: modifiersOf(event) }
}

/**
 * Whether a key is passed on as a key. What only writes comes as text, which works with the keyboards of
 * phones and of every language, and pasting comes by itself.
 */
export function isPassedAsKey(event: KeyboardEvent): boolean {
  const command = event.ctrlKey || event.metaKey
  if (command) return event.key.toLowerCase() !== 'v'
  return event.key.length > 1 && !['Dead', 'Process', 'Unidentified'].includes(event.key)
}
