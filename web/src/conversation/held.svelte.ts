import { later } from '../lib/lazy'
import type { Found } from './spot'

let spot: ((text: string) => Found[]) | undefined
// With nothing else to do it comes; what is sent before that waits for it.
const spotting = later(() => import('./spot').then((part) => (spot = part.spot)))

const DOTS = '••••••••'

/** Where what is being written is read and put back. */
export type Written = { get: () => string; set: (text: string) => void }

/** The text kept in one place of an object, to be read and put back. */
export const writtenIn = <Key extends string>(owner: Record<Key, string>, key: Key): Written => ({
  get: () => owner[key],
  set: (text) => (owner[key] = text),
})

type Holding = { text: string; found: Found[]; written: Written; go: (text: string) => void }

/** What waits for the person before it goes, because something in it looks like a password. */
export class Held {
  now = $state.raw<Holding>()

  /** While the part that looks is still coming: a second press sends nothing twice. */
  #looking = false

  /** Lets it go at once, or keeps it where it was written with what was found out of sight. */
  send(text: string, written: Written, go: (text: string) => void, standing = '') {
    const look = (find: (text: string) => Found[]) => {
      // What was put where a password went says "password" and is none.
      const found = find(text).filter(({ from }) => !standing || !text.startsWith(standing, from))
      if (found.length === 0) return go(text)
      this.now = { text, found, written, go }
      written.set(found.reduceRight((shown, { from, to }) => shown.slice(0, from) + DOTS + shown.slice(to), text))
    }
    if (spot) return look(spot)
    if (this.#looking) return
    this.#looking = true
    void spotting().then(
      (find) => {
        this.#looking = false
        look(find)
      },
      // Without the part that looks, nothing is held back.
      () => {
        this.#looking = false
        go(text)
      },
    )
  }

  cancel() {
    const { text, written } = this.now!
    written.set(text)
    this.now = undefined
  }

  anyway() {
    const { text, written, go } = this.now!
    written.set(text)
    this.now = undefined
    go(text)
  }

  /** The first one found, to be kept. */
  get secret(): string {
    const { text, found } = this.now!
    return text.slice(found[0]!.from, found[0]!.to)
  }

  /** Goes without the one that was kept: any other is asked about in turn. */
  without(standing: string) {
    const { text, found, written, go } = this.now!
    const rest = text.slice(0, found[0]!.from) + standing + text.slice(found[0]!.to)
    written.set(rest)
    this.now = undefined
    this.send(rest, written, go, standing)
  }
}

const each = new WeakMap<object, Held>()

/** The one of a conversation: whatever sends from it asks the same. */
export function heldOf(conversation: object): Held {
  let held = each.get(conversation)
  if (!held) each.set(conversation, (held = new Held()))
  return held
}
