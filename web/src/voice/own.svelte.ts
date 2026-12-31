/** How this person has the voice, asked of the server once it is needed and kept here. */
import type { App } from '../lib/app.svelte'
import type { VoiceOwn } from '../lib/protocol'

class Own {
  value = $state.raw<VoiceOwn>()
  #asked: Promise<void> | undefined

  /** `again` asks anew, for who may have changed it on another device. */
  load(app: App, again = false): Promise<void> {
    if (again) this.#asked = undefined
    return (this.#asked ??= app.ask({ type: 'voiceOwn' }).then(
      (own) => void (this.value = own),
      () => void (this.#asked = undefined),
    ))
  }

  /** Shown as chosen at once, and as it was again when the server does not take it. */
  async change(app: App, change: Partial<VoiceOwn>): Promise<void> {
    const before = this.value
    if (!before) return
    const own = { ...before, ...change }
    this.value = own
    try {
      await app.ask({ type: 'setVoiceOwn', own })
    } catch (error) {
      this.value = before
      throw error
    }
  }
}

export const voiceOwn = new Own()
