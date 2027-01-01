import { Refusal, type Reason } from './protocol'
import { why } from './refusal'

/** Something asked of the server from a screen: whether it is on its way, and why it did not work. */
export class Asking {
  busy = $state(false)
  failure = $state<string>()
  /** Which kind of why, for a screen that has something else to offer for one of them. */
  reason = $state<Reason>()
  /** What was asked last in turn, until it is done, and when the next one may go. */
  #last?: string
  #turn: Promise<unknown> = Promise.resolve()

  /** Does nothing while the last one is on its way. Says whether it worked. */
  run(work: () => Promise<unknown>): Promise<boolean> {
    if (this.busy) return Promise.resolve(false)
    this.failure = this.reason = undefined
    const going = this.#go(work)
    this.#turn = going
    return going
  }

  /**
   * For what is done quickly to one thing after another: it waits for its turn instead of being
   * lost. `what` tells one from the other, so that the same again, as by a double click, is not
   * done twice. A form of these does not hold its button while another is on its way.
   */
  inTurn(what: unknown, work: () => Promise<unknown>): Promise<boolean> {
    const written = JSON.stringify(what)
    if (written === this.#last) return Promise.resolve(false)
    this.#last = written
    // Not when its turn comes, which would take away why the one before it did not work.
    this.failure = this.reason = undefined
    const turn = this.#turn.then(() => this.#go(work))
    this.#turn = turn.then(() => {
      if (this.#last === written) this.#last = undefined
    })
    return turn
  }

  async #go(work: () => Promise<unknown>): Promise<boolean> {
    this.busy = true
    try {
      await work()
      return true
    } catch (error) {
      this.failure = why(error)
      this.reason = error instanceof Refusal ? error.reason : undefined
      return false
    } finally {
      this.busy = false
    }
  }
}
