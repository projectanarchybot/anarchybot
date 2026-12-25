import type { App } from '../lib/app.svelte'
import { now } from '../lib/clock.svelte'
import { t } from '../lib/page-texts'
import { CODE_DIGITS, enter, type Entry } from '../lib/session'

/** The code of the program typed at a door, and what came of it. */
export class CodeEntry {
  code = $state('')
  busy = $state(false)
  outcome = $state.raw<Entry>()
  /** Seconds left before it may be tried again. */
  wait = $derived(this.outcome?.is === 'locked' ? Math.max(0, Math.ceil((this.outcome.until - now()) / 1000)) : 0)
  problem = $derived.by(() => {
    if (this.outcome?.is === 'wrong') return t.enter.wrong
    if (this.outcome?.is === 'unreachable') return t.enter.unreachable
    return this.wait > 0 ? t.enter.tooMany(this.wait) : undefined
  })
  #app: App

  constructor(app: App) {
    this.#app = app
  }

  /** Says whether the field is to take the typing again. */
  async submit(): Promise<boolean> {
    if (this.code.length < CODE_DIGITS || this.busy || this.wait > 0) return false
    this.busy = true
    this.outcome = await enter(this.code)
    // The screen gives way once the server welcomes this tab, so the button stays busy until then.
    if (this.outcome.is === 'in') {
      this.#app.reconnect()
      return false
    }
    this.busy = false
    if (this.outcome.is === 'wrong') this.code = ''
    return true
  }
}
