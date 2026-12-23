import { t } from '../lib/texts'
import type words from '../lib/words/pages/ready-pt'

export type ReadyWords = typeof words

/** Read once `speakReady` is done. */
export let r: ReadyWords

export async function speakReady(): Promise<void> {
  const later = t.language.startsWith('pt') ? await import('../lib/words/pages/ready-pt') : await import('../lib/words/pages/ready-en')
  r = later.default
}
