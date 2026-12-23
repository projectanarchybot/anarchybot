/**
 * Keeps what was read from undoing a change. The server answers each question when it is done,
 * so what was read while a change was on its way may arrive after it and be from before it.
 */
export class Newest {
  /** A change moves this when it is sent and when it is answered. */
  #moves = 0

  /** The answer, or nothing for a read that a change crossed. */
  async answer<T>(asked: Promise<T>, reads: boolean): Promise<T | undefined> {
    if (!reads) this.#moves++
    const before = this.#moves
    const answer = await asked
    if (!reads) this.#moves++
    else if (before !== this.#moves) return undefined
    return answer
  }
}
