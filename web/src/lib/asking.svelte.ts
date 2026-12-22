import { why } from './refusal'

/** Something asked of the server from a screen: whether it is on its way, and why it did not work. */
export class Asking {
  busy = $state(false)
  failure = $state<string>()

  /** Does nothing while the last one is on its way. Says whether it worked. */
  async run(work: () => Promise<unknown>): Promise<boolean> {
    if (this.busy) return false
    this.busy = true
    this.failure = undefined
    try {
      await work()
      return true
    } catch (error) {
      this.failure = why(error)
      return false
    } finally {
      this.busy = false
    }
  }
}
