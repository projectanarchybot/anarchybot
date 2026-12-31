import { tongueOf } from '../lib/tongue'
import { t } from '../lib/texts'
import type words from '../lib/words/pages/ready-pt'

export type ReadyWords = typeof words

/** Read once `speakReady` is done. */
export let r: ReadyWords

export async function speakReady(): Promise<void> {
  const later = await {
    pt: () => import('../lib/words/pages/ready-pt'),
    en: () => import('../lib/words/pages/ready-en'),
    es: () => import('../lib/words/pages/ready-es'),
  }[tongueOf(t.language)]()
  r = later.default
}
