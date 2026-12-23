import type { App } from '../lib/app.svelte'
import { Asking } from '../lib/asking.svelte'
import type { Places } from '../lib/protocol'

/** The addresses other devices reach that are turned on and off here. */
export type Address = 'devices' | 'house'

type Kept = {
  app: App
  places: () => Places | undefined
  keep: (places: Places) => void
  /** Once one is turned and there is nothing more to say. */
  done?: () => void
}

/** Turning those addresses on and off, with what is asked before. Shown by `SwitchDialogs`. */
export class Switching {
  asking = new Asking()
  open = $state<'on' | 'off' | 'trouble'>()
  /** Which address is being turned on or off. */
  which = $state<Address>('devices')
  #kept: Kept

  constructor(kept: Kept) {
    this.#kept = kept
  }

  get places(): Places | undefined {
    return this.#kept.places()
  }

  look = (): Promise<boolean> => this.asking.run(async () => this.#kept.keep(await this.#kept.app.ask({ type: 'places' })))

  close = () => (this.open = undefined)

  /** Turning on waits for the code, and what would keep it off is said first. */
  turn(which: Address, on: boolean) {
    this.asking.failure = undefined
    this.which = which
    if (on) this.open = which === 'devices' && this.places?.private.trouble ? 'trouble' : 'on'
    else if (this.places?.needsCode) this.open = 'off'
    else void this.change(false)
  }

  showTrouble() {
    this.which = 'devices'
    this.open = 'trouble'
  }

  async change(on: boolean, code?: string) {
    const type = this.which === 'house' ? 'setNetwork' : 'setPrivate'
    const done = await this.asking.run(async () => this.#kept.keep(await this.#kept.app.ask({ type, on, ...(code !== undefined && { code }) })))
    if (!done) return
    this.open = this.which === 'devices' && on && this.places?.private.trouble ? 'trouble' : undefined
    if (this.open === undefined) this.#kept.done?.()
  }

  /** Looks again, and goes on to turning it on when nothing keeps it off anymore. */
  async retry() {
    if (!(await this.look())) return
    const now = this.places?.private
    if (now?.trouble === undefined) this.open = now?.on ? undefined : 'on'
    else if (now.trouble === 'gone') this.open = 'on'
    if (this.open === undefined) this.#kept.done?.()
  }
}
