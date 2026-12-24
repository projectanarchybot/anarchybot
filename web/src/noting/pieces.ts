/** How what is noted is cut into the pieces that go one by one, and when a meeting left on stops. */
import { HEARD_RATE, WAV_HEADER, wavOf } from '../voice/sound'

/** A piece is cut at the first quiet after this long, so that no word is cut in two. */
const SHORTEST = 25 * HEARD_RATE
const LONGEST = 30 * HEARD_RATE
/** How loud, from 0 to 1, is still somebody speaking. */
export const QUIET = 0.05

export class Cutter {
  #taken: Int16Array[] = []
  #length = 0

  /** Takes what was heard, and gives a whole piece once there is one. */
  take(samples: Int16Array, level: number): Blob | undefined {
    this.#taken.push(samples)
    this.#length += samples.length
    if (this.#length >= LONGEST || (this.#length >= SHORTEST && level < QUIET)) return this.rest()
  }

  /** What is left, as the recording the server takes. */
  rest(): Blob | undefined {
    if (this.#length === 0) return
    const view = wavOf(this.#length)
    let at = WAV_HEADER
    for (const samples of this.#taken) {
      for (const sample of samples) {
        view.setInt16(at, sample, true)
        at += 2
      }
    }
    this.#taken = []
    this.#length = 0
    return new Blob([view], { type: 'audio/wav' })
  }
}

/** After this long hearing nothing it asks whether the meeting goes on. */
export const SILENCE_MS = 10 * 60_000
/** And after this long more, with no answer, it pauses. */
export const ANSWER_MS = 5 * 60_000
/** As long as one meeting is listened to. */
export const LIMIT_MS = 4 * 60 * 60_000

export type Watch = 'listen' | 'ask' | 'silent' | 'limit'

/** What to do after listening for `listened`, the last `quiet` of it without a sound. */
export function watch(listened: number, quiet: number): Watch {
  if (listened >= LIMIT_MS) return 'limit'
  if (quiet >= SILENCE_MS + ANSWER_MS) return 'silent'
  return quiet >= SILENCE_MS ? 'ask' : 'listen'
}
