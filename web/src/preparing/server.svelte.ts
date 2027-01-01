import { onMount } from 'svelte'
import { useApp } from '../lib/app.svelte'
import { Asking } from '../lib/asking.svelte'
import { browserSaid } from '../lib/browserSaid'
import { whole } from '../lib/format'
import type { Computer } from '../lib/protocol'

export const SYSTEMS = { linux: 'Linux', macos: 'macOS', windows: 'Windows' } as const

export const gigabytes = (bytes: number): string => `${whole.format(bytes / 2 ** 30)} GB`

/** What the first question, and the card beside it, know of the server. Made where a component starts. */
export class ServerState {
  app = useApp()
  computer = $state.raw<Computer>()
  /** What is read, what moves on and what names are apart, so that none waits for another. */
  looking = new Asking()
  moving = new Asking()
  naming = new Asking()
  #named: Promise<boolean> = Promise.resolve(true)

  /** Some way to have an account of the AI is there. */
  connected = $derived.by(() => {
    const { settings, workspace } = this.app
    return settings !== undefined && (settings.engines.some((engine) => engine.account) || settings.providers.length > 0 || !!workspace?.models.tools?.length)
  })
  /** With neither program nor another way to have an account, no bot could think. */
  blocked = $derived.by(() => {
    const { settings, workspace } = this.app
    return settings !== undefined && !settings.engines.some((engine) => engine.installed) && settings.providers.length === 0 && !workspace?.models.tools?.length
  })
  /** The computer lacks something the bots need. */
  lacking = $derived(this.computer !== undefined && (!this.computer.internet || !!browserSaid(this.app.workspace)?.missing))

  constructor() {
    onMount(() => void this.look())
  }

  look(): Promise<boolean> {
    return this.looking.run(() => Promise.all([this.app.change({ type: 'settings' }), this.app.ask({ type: 'computer' }).then((computer) => (this.computer = computer))]))
  }

  rename(name: string): void {
    this.#named = this.naming.run(() => this.app.ask({ type: 'setServerName', name }))
  }

  /** Every tab is told by the server, and shows the step it says. */
  go = (step: number): Promise<boolean> => this.moving.run(() => this.app.ask({ type: 'prepare', step }))

  /** Once the name that was typed is kept: one that was refused stays to be seen. */
  async goOn(step: number): Promise<void> {
    if (await this.#named) await this.go(step)
  }
}
