/** Sends the pieces in order, one at a time, as long as it takes: a fallen network loses nothing. */
import type { Kept, Piece } from './keep'

/** `gone`: the server takes these notes no more. `closed`: it takes nothing from this browser now. */
export type Sent = 'sent' | 'gone' | 'closed'

const WAITS = [1000, 2000, 4000, 8000, 15_000, 30_000]

export class Sender {
  #sending: Promise<Sent> | undefined
  #stopped = false
  /** Something was put while it was sending, so that the end is looked for once more. */
  #again = false
  #id: string
  #kept: Kept
  #send: (piece: Piece) => Promise<number>
  #wait: (ms: number) => Promise<void>

  constructor(id: string, kept: Kept, send: (piece: Piece) => Promise<number>, wait: (ms: number) => Promise<void>) {
    this.#id = id
    this.#kept = kept
    this.#send = send
    this.#wait = wait
  }

  /** Sends what waits, or joins the sending that goes on. */
  all(): Promise<Sent> {
    this.#again = true
    this.#sending ??= this.#run()
    return this.#sending
  }

  stop(): void {
    this.#stopped = true
  }

  async #run(): Promise<Sent> {
    let failed = 0
    try {
      while (!this.#stopped) {
        this.#again = false
        const piece = await this.#kept.next(this.#id)
        if (!piece) {
          if (this.#again) continue
          return 'sent'
        }
        const status = await this.#send(piece).catch(() => 0)
        if (status === 404) return 'gone'
        if (status === 401 || status === 403) return 'closed'
        // One that can never be heard goes too: sending it again changes nothing.
        if ((status >= 200 && status < 300) || status === 413 || status === 422) {
          await this.#kept.drop(this.#id, piece.number)
          failed = 0
        } else await this.#wait(WAITS[Math.min(failed++, WAITS.length - 1)]!)
      }
      return 'closed'
    } finally {
      // Cleared as it ends, so that nothing put after the last look joins one that is over.
      this.#sending = undefined
    }
  }
}
