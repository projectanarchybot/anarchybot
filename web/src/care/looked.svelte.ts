import { createContext } from 'svelte'
import { useApp } from '../lib/app.svelte'
import type { Checkup, Question, Space } from '../lib/protocol'

/**
 * What the server said of itself, for the card of the server and the card of each thing: what both
 * want at once is asked once. Made where a component starts.
 */
export class Looked {
  app = useApp()
  checkup = $state.raw<Checkup>()
  space = $state.raw<Space>()
  #checking?: Promise<void>
  #measuring?: Promise<void>

  /** Looks at how the server is, or waits for the looking that goes on. */
  check(): Promise<void> {
    this.#checking ??= this.tell({ type: 'checkup' }).finally(() => (this.#checking = undefined))
    return this.#checking
  }

  measure(): Promise<void> {
    this.#measuring ??= this.free({ type: 'space' }).finally(() => (this.#measuring = undefined))
    return this.#measuring
  }

  /** What changes something and answers how the server is afterwards. */
  async tell(question: Extract<Question, { type: 'checkup' | 'repair' }>): Promise<void> {
    this.checkup = await this.app.ask(question)
  }

  async free(question: Extract<Question, { type: 'space' | 'cleanSpace' }>): Promise<void> {
    this.space = await this.app.ask(question)
  }

  /** Takes away a program installed for a task. */
  async remove(key: string): Promise<void> {
    const { extras } = await this.app.ask({ type: 'removeExtra', key })
    if (this.space) this.space = { ...this.space, extras }
  }
}

export const [useLooked, provideLooked] = createContext<Looked>()
