import { onDestroy } from 'svelte'
import type { App } from '../lib/app.svelte'
import { Refusal, type Question, type Sensitive } from '../lib/protocol'
import { toSite } from './returning'

const AGAIN_MS = 3000

/** A command that asks whether the person is there. The one of leaving is written beside the one of joining. */
type Proven = Extract<Question, { type: Exclude<Sensitive, 'leaveAccount'> }> | { type: 'leaveAccount' }

/**
 * In place of the code of the program, once this computer is of an account: the person says on its
 * site that it is them. Made where a component starts.
 */
export class Proof {
  /** The site is not reached, and is tried again. */
  offline = $state(false)
  /** This page is not one the site sends back to, so the code is asked for as before. */
  #elsewhere = $state(false)
  #again?: ReturnType<typeof setTimeout>
  #app: App

  constructor(app: App) {
    this.#app = app
    onDestroy(() => this.stop())
  }

  get byAccount(): boolean {
    return this.#app.workspace?.anywhere?.joined === true && !this.#elsewhere
  }

  /** Goes to the site, and `command` is done on the way back. */
  async go(command: Proven): Promise<void> {
    this.stop()
    try {
      toSite(await this.#app.ask({ type: 'confirmPerson', action: command.type }), command)
    } catch (error) {
      if (error instanceof Refusal && error.reason === 'invalid') this.#elsewhere = true
      else if (error instanceof Refusal && error.reason === 'offline') {
        this.offline = true
        this.#again = setTimeout(() => void this.go(command).catch(() => this.stop()), AGAIN_MS)
      } else throw error
    }
  }

  stop(): void {
    clearTimeout(this.#again)
    this.offline = false
  }
}
