/** For how long a finger is held still to open the menu. */
const HELD_MS = 500
/** A finger that moved this far is scrolling. */
const SLIPPED = 10

let timer: ReturnType<typeof setTimeout> | undefined
let start = { x: 0, y: 0 }
const stop = () => clearTimeout(timer)

/**
 * What a row listens to for a finger held on it. Held on the words, a finger selects them, as it
 * always did: the menu opens when held on the rest. Given as attributes, so that thousands of rows
 * add no listener of their own.
 */
export const holding = (held: () => void) => ({
  onpointerdown: (event: PointerEvent) => {
    stop()
    if (event.pointerType !== 'touch' || (event.target as Element).closest('.markdown, button, a, input')) return
    start = { x: event.clientX, y: event.clientY }
    timer = setTimeout(held, HELD_MS)
  },
  onpointermove: (event: PointerEvent) => {
    if (Math.hypot(event.clientX - start.x, event.clientY - start.y) > SLIPPED) stop()
  },
  onpointerup: stop,
  // Follows a touch the browser took for scrolling.
  onpointerout: stop,
})
