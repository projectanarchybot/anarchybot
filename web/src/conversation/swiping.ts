/** A message dragged to the right under a finger is replied to, as by "Responder a esta" of its menu. */
import type { ConversationView } from '../lib/conversation.svelte'
import { excerpt, quote } from './quoting'

/** The system takes what starts this close to a side of the screen to go back. */
const EDGE = 24
/** A finger that moved less than this has not chosen where to go. */
const SLOP = 10
/** From here on, lifting the finger replies. */
const ENOUGH = 56
const FARTHEST = 72

/** A table or a line of code wider than the screen keeps the finger for itself. */
function scrollsSideways(target: Element, row: Element): boolean {
  for (let one: Element | null = target; one && one !== row; one = one.parentElement) {
    if (one.scrollWidth > one.clientWidth && /auto|scroll/.test(getComputedStyle(one).overflowX)) return true
  }
  return false
}

export function swipeToReply(row: HTMLElement, conversation: ConversationView, messageId: string): () => void {
  let from: PointerEvent | undefined
  let by = 0
  const heard = new AbortController()
  const listen = (type: 'pointerdown' | 'pointermove' | 'pointerup' | 'pointercancel', hear: (event: PointerEvent) => void) =>
    row.addEventListener(type, hear, { signal: heard.signal, passive: true })

  function settle() {
    from = undefined
    by = 0
    row.style.transform = ''
    delete row.dataset.dragged
    delete row.dataset.armed
  }

  // The browser keeps scrolling up and down, and leaves what goes sideways to be heard here.
  row.style.touchAction = 'pan-y pinch-zoom'
  listen('pointerdown', (event) => {
    settle()
    const target = event.target as Element
    if (event.pointerType !== 'touch' || !event.isPrimary || event.clientX < EDGE || event.clientX > innerWidth - EDGE) return
    // With words selected, the finger is moving where the selection ends.
    if (getSelection()?.isCollapsed === false || target.closest('input, textarea') || scrollsSideways(target, row)) return
    from = event
  })
  listen('pointermove', (event) => {
    if (!from || event.pointerId !== from.pointerId) return
    const across = event.clientX - from.clientX
    if (row.dataset.dragged === undefined) {
      const down = Math.abs(event.clientY - from.clientY)
      if (Math.hypot(across, down) < SLOP) return
      if (across <= down) return settle()
      row.dataset.dragged = ''
    }
    by = Math.min(Math.max(across, 0), FARTHEST)
    row.style.transform = `translateX(${by}px)`
    row.toggleAttribute('data-armed', by >= ENOUGH)
  })
  listen('pointerup', () => {
    if (by >= ENOUGH) quote(conversation, messageId, excerpt(row))
    settle()
  })
  listen('pointercancel', settle)

  return () => {
    heard.abort()
    settle()
    row.style.touchAction = ''
  }
}
