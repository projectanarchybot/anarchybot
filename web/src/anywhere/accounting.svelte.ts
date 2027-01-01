import type { App } from '../lib/app.svelte'
import { Asking } from '../lib/asking.svelte'
import type { Places, PlacesQuestion } from '../lib/protocol'

type Kept = { app: App; places: () => Places | undefined; keep: (places: Places) => void }
type Asked = Extract<PlacesQuestion, { type: 'joinAccount' | 'leaveAccount' | 'cancelJoin' | 'setLending' }>

/** What the card asks of the account: in and out, with what is asked before, which `AccountDialogs`
 * shows, and lending. */
export class Accounting {
  asking = new Asking()
  open = $state<'join' | 'leave'>()
  /** This page asked to join, and goes to the site as soon as where it is comes. */
  going = $state(false)
  #kept: Kept

  constructor(kept: Kept) {
    this.#kept = kept
  }

  get places(): Places | undefined {
    return this.#kept.places()
  }

  /** A computer open to others is put in an account by who hosts it: the window says so. */
  join(): void {
    this.asking.failure = undefined
    if (this.places?.needsCode) this.open = 'join'
    else void this.#join()
  }

  leave(): void {
    this.asking.failure = undefined
    if (this.places?.needsCode) this.open = 'leave'
    else void this.ask({ type: 'leaveAccount' })
  }

  /** Left without going to the site, what was asked of it is not good anymore. */
  notNow(): void {
    const asked = this.going || this.places?.account?.joining
    this.open = undefined
    this.going = false
    if (asked) void this.ask({ type: 'cancelJoin' })
  }

  async #join(): Promise<void> {
    this.going = true
    if (!(await this.ask({ type: 'joinAccount' }))) this.going = false
  }

  ask(question: Asked): Promise<boolean> {
    return this.asking.run(async () => this.#kept.keep(await this.#kept.app.ask(question)))
  }
}
