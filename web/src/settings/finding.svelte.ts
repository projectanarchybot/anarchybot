/** Taking the person from the search of the settings, or from an answer, to the card they looked for. */
import type { CardName } from './groups'

export type Findable = CardName | 'voce' | 'ausente' | 'modo' | 'regras' | 'feitos' | 'ajuda' | 'jeito'

export const sought = $state<{ name?: Findable }>({})

/** How long the line around a card one was taken to stays, in milliseconds. */
const LINE_STAYS_MS = 1600

/**
 * Brings a card into view with the focus on it, and keeps it there while what is above it arrives,
 * until the person moves.
 */
export function bringIntoView(card: HTMLElement): () => void {
  const bring = () => card.scrollIntoView({ block: 'nearest' })
  bring()
  card.focus({ preventScroll: true })
  // In a window that is still to open, the window gives it the focus as it does.
  card.dataset.autofocus = ''
  // It says where one landed, and then goes, for the keyboard too.
  const fade = setTimeout(() => (card.style.outline = 'none'), LINE_STAYS_MS)
  const left = () => {
    clearTimeout(fade)
    card.style.outline = ''
  }
  card.addEventListener('focusout', left, { once: true })
  const grown = new ResizeObserver(bring)
  const moved = new AbortController()
  const stop = () => {
    grown.disconnect()
    moved.abort()
  }
  for (const type of ['wheel', 'pointerdown', 'keydown'] as const) addEventListener(type, stop, { capture: true, passive: true, signal: moved.signal })
  if (card.parentElement) grown.observe(card.parentElement)
  return stop
}

/** Brings the card that was looked for into view and marks it, until the person moves on from it. */
export const marked = (name: Findable) => (card: HTMLElement) => {
  if (sought.name !== name) return
  const stop = bringIntoView(card)
  card.style.outline = '2px solid var(--blue)'
  card.style.outlineOffset = '2px'
  const unmark = () => {
    card.style.outlineOffset = ''
    // The focus is also lost when what holds it leaves the screen, in the middle of an update,
    // where no state may be written.
    queueMicrotask(() => {
      if (sought.name === name) sought.name = undefined
    })
  }
  card.addEventListener('focusout', unmark, { once: true })
  return () => {
    stop()
    card.removeEventListener('focusout', unmark)
  }
}
