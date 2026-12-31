/** Several requests answered from one list: what is on its way, and a list that just moved. */
import { SvelteSet } from 'svelte/reactivity'
import type { App } from '../lib/app.svelte'
import { Asking } from '../lib/asking.svelte'
import type { Answer, Request } from '../lib/protocol'

/** A list that has just moved is not pressed: the click was meant for what stood there before. */
const SETTLING_MS = 400

export class Many {
  readonly asking = new Asking()
  readonly sent = new SvelteSet<string>()
  #settling = $state(false)

  /** Made while a component is being set up, so that it follows the list for as long as it is shown. */
  constructor(
    private readonly app: App,
    requests: () => Request[],
  ) {
    // A string, so that only another set of requests counts as the list having moved.
    const ids = $derived(
      requests()
        .map((one) => one.approval.id)
        .join(),
    )
    let known: string | undefined
    $effect(() => {
      const first = known === undefined
      known = ids
      if (first) return
      this.#settling = true
      const timer = setTimeout(() => (this.#settling = false), SETTLING_MS)
      return () => clearTimeout(timer)
    })
  }

  get still(): boolean {
    return this.asking.busy || this.#settling
  }

  /**
   * Each is answered by its own id, so what arrives meanwhile is never part of it. `together`: a
   * yes given to several, which the server refuses for one that is answered by itself.
   */
  reply(answer: Answer, to: string[], together?: true) {
    void this.asking.run(async () => {
      const results = await Promise.allSettled(
        to.map(async (approvalId) => {
          this.sent.add(approvalId)
          try {
            await this.app.ask({ type: 'answer', approvalId, answer, together })
          } catch (error) {
            this.sent.delete(approvalId)
            throw error
          }
        }),
      )
      const failed = results.find((result) => result.status === 'rejected')
      if (failed) throw failed.reason
    })
  }
}
