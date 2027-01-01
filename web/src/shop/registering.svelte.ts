/** Registering a service of the store: what is typed, whose it is and what the button does next. */

import { untrack } from 'svelte'
import type { App } from '../lib/app.svelte'
import { Asking } from '../lib/asking.svelte'
import { t } from '../lib/page-texts'
import type { Registrable, Registration } from '../lib/protocol'
import { FIELDS, guided, isVault, registrationWords, type Guided, type RegistrationWords } from './registration'

export class Registering {
  readonly asking = new Asking()
  readonly provider: Registrable
  readonly #app: App
  words = $state.raw<RegistrationWords>()
  /** Lives only while the dialog is open. */
  values = $state<Record<string, string>>({})
  /** A password vault is a person's own unless whoever runs the house says it is everyone's. */
  whose = $state<'mine' | 'house'>('mine')
  /** The bots the vault is given to, as the switches stand. */
  agents = $state<string[]>([])

  /** Called while the component that shows it starts. */
  constructor(app: App, provider: Registrable) {
    this.#app = app
    this.provider = provider
    void registrationWords().then((found) => (this.words = found))
    const kept = $derived((this.registered?.agents ?? []).join())
    $effect(() => {
      const agents = kept ? kept.split(',') : []
      untrack(() => (this.agents = agents))
    })
  }

  get vault(): boolean {
    return isVault(this.provider)
  }

  get house(): boolean {
    return !this.vault || this.whose === 'house'
  }

  get registered(): Registration | undefined {
    return this.#app.settings?.registrations.find((one) => one.provider === this.provider && one.house === this.house)
  }

  /** What is the house's is registered by who runs it; a vault of one's own, by oneself. */
  get may(): boolean {
    return this.house ? this.#app.manages : this.#app.participates
  }

  get #changed(): boolean {
    return [...this.agents].sort().join() !== [...(this.registered?.agents ?? [])].sort().join()
  }

  /** What the button at the foot of the dialog does, when there is something to keep. */
  get action(): { label: string; run: () => void } | undefined {
    if (!this.words || !this.may) return
    if (!this.registered) {
      const provider = this.provider
      return guided(provider) ? { label: t.form.save, run: () => void this.#register(provider) } : undefined
    }
    if (this.vault && this.#changed) return { label: t.form.save, run: () => void this.#giveBots() }
  }

  forget(): void {
    void this.asking.run(() => this.#app.change({ type: 'unregister', provider: this.provider, house: this.#ofHouse }))
  }

  /** Said only for a vault: the rest is always the house's. */
  get #ofHouse(): true | undefined {
    return (this.vault && this.house) || undefined
  }

  async #register(provider: Guided): Promise<void> {
    // The server trims each one and refuses what is missing, which is then said over the fields.
    const values = Object.fromEntries(FIELDS[provider].map((field) => [field, this.values[field] ?? '']))
    const agents = this.vault ? this.agents : undefined
    const done = await this.asking.run(() => this.#app.change({ type: 'register', provider, values, house: this.#ofHouse, agents, language: window.language }))
    if (done) this.values = {}
  }

  async #giveBots(): Promise<void> {
    await this.asking.run(() => this.#app.change({ type: 'setVaultBots', provider: this.provider, house: this.#ofHouse, agents: this.agents }))
  }
}
