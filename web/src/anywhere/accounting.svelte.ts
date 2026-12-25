import type { App } from '../lib/app.svelte'
import { Asking } from '../lib/asking.svelte'
import type { Places, PlacesQuestion } from '../lib/protocol'

type Kept = { app: App; places: () => Places | undefined; keep: (places: Places) => void }
type Asked = Extract<PlacesQuestion, { type: 'joinAccount' | 'leaveAccount' | 'cancelJoin' }>

/** Putting this computer in the account and taking it out, with what is asked before. Shown by `AccountDialogs`. */
export class Accounting {
  asking = new Asking()
  open = $state<'join' | 'leave'>()
  #kept: Kept

  constructor(kept: Kept) {
    this.#kept = kept
  }

  get places(): Places | undefined {
    return this.#kept.places()
  }

  /** Where no code of the program is needed, the one to compare on the site is asked for at once. */
  join(): void {
    this.asking.failure = undefined
    this.open = 'join'
    if (!this.places?.needsCode && !this.places?.account?.joining) void this.ask({ type: 'joinAccount' })
  }

  leave(): void {
    this.asking.failure = undefined
    if (this.places?.needsCode) this.open = 'leave'
    else void this.ask({ type: 'leaveAccount' })
  }

  /** Left without joining, the code to compare is not good anymore. */
  notNow(): void {
    const joining = this.places?.account?.joining
    this.open = undefined
    if (joining) void this.ask({ type: 'cancelJoin' })
  }

  ask(question: Asked): Promise<boolean> {
    return this.asking.run(async () => this.#kept.keep(await this.#kept.app.ask(question)))
  }
}
