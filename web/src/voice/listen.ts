import type { Language } from '../lib/preferences'
import { tongueOf } from '../lib/tongue'
import type { App } from '../lib/app.svelte'
import { t } from '../lib/page-texts'
import type { Voice } from '../lib/protocol'
import { player } from './player.svelte'
import { SPOKEN_RATE } from './sound'

/** The one of the two languages that are spoken which the page is in. */
export const spokenLanguage = (): Language => tongueOf(t.language)

/** Starts what a bot wrote sounding, or pauses it. With a `piece` of it selected, only that is read. */
export function listenTo(app: App, messageId: string, piece?: string): void {
  // A selection starts afresh, also over the same message.
  if (piece && player.key === messageId) player.stop()
  player.toggle(messageId, SPOKEN_RATE, (signal) => app.sound({ messageId, language: spokenLanguage(), piece }, signal))
}

export const voiceKey = (voice: Voice): string => `voice:${voice}`

/** Starts the sample of a voice, or pauses it. */
export function hearVoice(app: App, voice: Voice): void {
  player.toggle(voiceKey(voice), SPOKEN_RATE, (signal) => app.sound({ voice, language: spokenLanguage() }, signal))
}
