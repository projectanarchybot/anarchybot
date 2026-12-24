import type { App } from '../lib/app.svelte'
import { t } from '../lib/page-texts'
import type { Voice } from '../lib/protocol'
import { player } from './player.svelte'
import { SPOKEN_RATE } from './sound'

/** The one of the two languages that are spoken which the page is in. */
export const spokenLanguage = (): 'pt' | 'en' => (t.language.startsWith('pt') ? 'pt' : 'en')

/** Starts what a bot wrote sounding, or pauses it. */
export function listenTo(app: App, messageId: string): void {
  player.toggle(messageId, SPOKEN_RATE, (signal) => app.sound({ messageId, language: spokenLanguage() }, signal))
}

export const voiceKey = (voice: Voice): string => `voice:${voice}`

/** Starts the sample of a voice, or pauses it. */
export function hearVoice(app: App, voice: Voice): void {
  player.toggle(voiceKey(voice), SPOKEN_RATE, (signal) => app.sound({ voice, language: spokenLanguage() }, signal))
}
