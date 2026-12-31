/** Taking the person from the search of the settings, or from an answer, to the card they looked for. */
import type { CardName } from './groups'

export type Findable = CardName | 'voce' | 'ausente' | 'modo' | 'regras' | 'feitos' | 'ajuda' | 'jeito'

export const sought = $state<{ name?: Findable }>({})

/** Brings the card that was looked for into view and marks it, until the person moves on from it. */
export const marked = (name: Findable) => (card: HTMLElement) => {
  if (sought.name !== name) return
  card.scrollIntoView({ block: 'nearest' })
  card.focus({ preventScroll: true })
  card.style.outline = '2px solid var(--blue)'
  card.style.outlineOffset = '2px'
  const unmark = () => {
    card.style.outline = card.style.outlineOffset = ''
    sought.name = undefined
  }
  card.addEventListener('focusout', unmark, { once: true })
  return () => card.removeEventListener('focusout', unmark)
}
