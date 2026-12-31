/**
 * Lets a line of a list be taken to another place by a mouse or by a finger. The browser's own
 * drag, which the lists of bots use, does not start under a finger that may also be scrolling
 * the dialog, so this one follows the pointer: a mouse drags at once, a finger after holding.
 */

/** How long a finger holds still before the line follows it, and how far it may tremble. */
const HOLD_MS = 300
const STILL_PX = 8

/** `move` is told the id of the line and the place it is taken to, as it goes. */
export const reorders = (move: (id: string, to: number) => void) => (list: HTMLElement) => {
  let line: HTMLElement | undefined
  let start = 0
  let dragging = false
  let waiting: ReturnType<typeof setTimeout> | undefined
  const gesture = new AbortController()
  let following: AbortController | undefined

  function hold() {
    if (!line) return
    dragging = true
    line.dataset.held = ''
  }

  function letGo() {
    clearTimeout(waiting)
    following?.abort()
    delete line?.dataset.held
    line = undefined
    dragging = false
  }

  function follow({ clientY, pointerType }: PointerEvent) {
    if (!line) return
    if (!dragging) {
      if (Math.abs(clientY - start) <= STILL_PX) return
      // A finger that moves before it held is scrolling.
      if (pointerType === 'touch') return letGo()
      hold()
    }
    const others = [...list.querySelectorAll<HTMLElement>(':scope > li[data-card]')].filter((one) => one !== line)
    const to = others.filter((one) => clientY > one.getBoundingClientRect().top + one.offsetHeight / 2).length
    move(line.dataset.card!, to)
  }

  list.addEventListener(
    'pointerdown',
    (event) => {
      const target = event.target as Element
      const pressed = target.closest<HTMLElement>('li[data-card]')
      if (!pressed || event.button !== 0 || target.closest('button, input')) return
      letGo()
      line = pressed
      start = event.clientY
      following = new AbortController()
      const { signal } = following
      // On the window: the line that moves in the list would lose a capture of its own.
      window.addEventListener('pointermove', follow, { signal })
      window.addEventListener('pointerup', letGo, { signal })
      window.addEventListener('pointercancel', letGo, { signal })
      if (event.pointerType === 'touch') waiting = setTimeout(hold, HOLD_MS)
    },
    { signal: gesture.signal },
  )
  // A held line must not scroll the dialog with it.
  list.addEventListener('touchmove', (event) => dragging && event.preventDefault(), { passive: false, signal: gesture.signal })

  return () => {
    letGo()
    gesture.abort()
  }
}
