import { untrack } from 'svelte'
import { useApp } from '../../lib/app.svelte'
import { Asking } from '../../lib/asking.svelte'
import type { General, GeneralQuestion, ProgramState } from '../../lib/protocol'

/** While the program is busy with itself, how it goes is asked for this often, in milliseconds. */
const BUSY = 1000
/** And what runs behind, the rest of the time. */
const RESTING = 10_000

/** A newer version, apart from the one that was just gone back from, which is no news. */
export const newer = (program: ProgramState): string | undefined =>
  program.latest === program.wentBack?.version ? undefined : program.latest

/** The general settings while their cards are on the screen. Made where a component starts. */
export class GeneralSettings {
  app = useApp()
  now = $state.raw<General | undefined>()
  asking = new Asking()
  /** Apart, so that only its change, and not each answer, starts the asking again. */
  #busy = $derived(this.now?.program?.busy !== undefined)

  constructor() {
    $effect(() => {
      // What is asked again tells nothing new of a failure.
      const read = () => void this.#ask({ type: 'general' }).catch(() => {})
      const every = setInterval(read, this.#busy ? BUSY : RESTING)
      untrack(read)
      return () => clearInterval(every)
    })
  }

  /** Changes something, and says whether it worked. Another change waits for its turn. */
  change(question: GeneralQuestion): Promise<boolean> {
    return this.asking.inTurn(question, () => this.#ask(question))
  }

  async #ask(question: GeneralQuestion) {
    this.now = await this.app.ask(question)
  }
}
