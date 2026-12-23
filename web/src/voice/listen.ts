import type { App } from '../lib/app.svelte'
import { t } from '../lib/page-texts'
import { player } from './player.svelte'
import { SPOKEN_RATE } from './sound'

/** Starts what a bot wrote sounding, or pauses it. */
export function listenTo(app: App, messageId: string): void {
  const language = t.language.startsWith('pt') ? 'pt' : 'en'
  player.toggle(messageId, SPOKEN_RATE, (signal) => app.sound({ messageId, language }, signal))
}
