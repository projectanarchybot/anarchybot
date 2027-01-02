import type { App } from '../lib/app.svelte'
import { Asking } from '../lib/asking.svelte'
import type { Trial } from '../lib/protocol'

/**
 * A notice sent to try the channels with: it says where it arrived and, where it did not, why. Made
 * by the page of the settings, since a phone has its button in the title and its answer in the card.
 */
export class NoticeTrial {
  #app: App
  #asking = new Asking()
  trials = $state.raw<Trial[]>([])
  sending = $state(false)
  failure = $derived(this.#asking.failure)

  constructor(app: App) {
    this.#app = app
  }

  async send() {
    this.sending = true
    this.trials = []
    await this.#asking.run(async () => (this.trials = await this.#app.ask({ type: 'testNotices', language: window.language })))
    this.sending = false
  }
}
