/** Linking a service, from the touch on the button to the person coming back from it. */

import type { App } from '../lib/app.svelte'
import { Asking } from '../lib/asking.svelte'

/** Past this, nobody is coming back from the page they were sent to. */
const TOO_LONG_MS = 10 * 60 * 1000

export type Step =
  | { at: 'idle' | 'slow' | 'unwelcome' }
  /** `blocked`: the browser opened no tab. `closed`: the one it opened is gone. */
  | { at: 'waiting'; id: string; path: string; host: string; blocked: boolean; closed: boolean }

export class LinkFlow {
  readonly asking = new Asking()
  step = $state.raw<Step>({ at: 'idle' })
  readonly #app: App
  #watch: ReturnType<typeof setInterval> | undefined

  constructor(app: App) {
    this.#app = app
  }

  /** Called while the click is handled: the browser only lets a tab open then. */
  async start(service: string, house: boolean, byBrowser: boolean): Promise<void> {
    if (this.asking.busy) return
    this.stop()
    const tab = byBrowser ? window.open('', '_blank') : null
    await this.asking.run(async () => {
      const next = await this.#app.ask({ type: 'linkService', service, house: house || undefined })
      if (next.state === 'visit') this.#send(tab, next)
      else if (next.state === 'unwelcome') this.step = { at: 'unwelcome' }
      await this.#app.change({ type: 'settings' })
    })
    if (this.step.at !== 'waiting') tab?.close()
  }

  /** The way back failed: where the browser stopped is typed by hand. */
  finish(address: string): Promise<boolean> {
    return this.asking.run(() => this.#app.change({ type: 'finishSignIn', address }))
  }

  stop(): void {
    clearInterval(this.#watch)
    this.step = { at: 'idle' }
  }

  #send(tab: Window | null, { id, path, host }: { id: string; path: string; host: string }): void {
    if (tab) {
      // The page of the service gets no hold of this one.
      tab.opener = null
      tab.location.replace(new URL(path, location.href))
    }
    this.step = { at: 'waiting', id, path, host, blocked: !tab, closed: false }
    const since = Date.now()
    this.#watch = setInterval(() => {
      if (Date.now() - since > TOO_LONG_MS) {
        clearInterval(this.#watch)
        this.step = { at: 'slow' }
      } else if (tab?.closed && this.step.at === 'waiting' && !this.step.closed) {
        this.step = { ...this.step, closed: true }
      }
    }, 1000)
  }
}
