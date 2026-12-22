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
  const later = first.language.startsWith('pt') ? await import('./words/pages/pt') : await import('./words/pages/en')
  t = { ...first, ...later.default }
}
