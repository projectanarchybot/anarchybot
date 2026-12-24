import { untrack } from 'svelte'
import { useApp } from '../../lib/app.svelte'
import { Asking } from '../../lib/asking.svelte'
import type { General, GeneralQuestion } from '../../lib/protocol'

/** While the program is busy with itself, how it goes is asked for this often, in milliseconds. */
const BUSY = 1000
/** And what runs behind, the rest of the time. */
const RESTING = 10_000

/** The general settings while their cards are on the screen. Made where a component starts. */
export class GeneralSettings {
  app = useApp()
  now = $state.raw<General | undefined>()
  asking = new Asking()
  /** Apart, so that only its change, and not each answer, starts the asking again. */
  #busy = $derived(this.now?.program?.busy !== undefined)
  /** The change asked last, until it is done, and when the next one may go. */
  #last?: string
  #turn = Promise.resolve()

  constructor() {
    $effect(() => {
      // What is asked again tells nothing new of a failure.
      const read = () => void this.#ask({ type: 'general' }).catch(() => {})
      const every = setInterval(read, this.#busy ? BUSY : RESTING)
      untrack(read)
      return () => clearInterval(every)
    })
  }

  /**
   * Changes something, and says whether it worked. Another change waits for its turn instead of
   * being lost; the same one again, as by a double click, is not asked twice. So a form of these
   * does not hold its button while another change is on its way.
   */
  change(question: GeneralQuestion): Promise<boolean> {
    const written = JSON.stringify(question)
    if (written === this.#last) return Promise.resolve(false)
    this.#last = written
    const turn = this.#turn.then(() => this.asking.run(() => this.#ask(question)))
    this.#turn = turn.then(() => {
      if (this.#last === written) this.#last = undefined
    })
    return turn
  }

  async #ask(question: GeneralQuestion) {
    this.now = await this.app.ask(question)
  }
}
