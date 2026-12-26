import { tongueOf } from './tongue'
import { t as first } from './texts'
import type { Words } from './words/pt'
import type { PageWords } from './words/pages/pt'

/**
 * The words of `texts.ts` and those of the pages, panels and dialogs that open later. They are here only once one of those
 * is, so nothing of the first screen reads them.
 */
export let t: Words & PageWords

let speaking: Promise<void> | undefined

/** Before anything that reads `t` is loaded. `lazy` does it. */
export function speakPages(): Promise<void> {
  return (speaking ??= load())
}

async function load(): Promise<void> {
  const later = await { pt: () => import('./words/pages/pt'), en: () => import('./words/pages/en'), es: () => import('./words/pages/es') }[tongueOf(first.language)]()
  t = { ...first, ...later.default }
}
