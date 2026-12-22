import { Asking } from './asking.svelte'
import { Refusal } from './protocol'

/**
 * Something written over a version of it on the server: saving it finds out whether someone else
 * changed it meanwhile, and lets the person choose which of the two stays.
 */
export class Editing<Fields extends { version: number }, Theirs extends { version: number }> {
  readonly asking = new Asking()
  /** As it was when the writing began. */
  saved = $state.raw<Fields>() as Fields
  draft = $state<Fields>() as Fields
  /** As someone else left it. */
  theirs = $state.raw<Theirs>()
  #put: (written: Fields) => Promise<unknown>
  #get: (written: Fields) => Promise<Theirs>
  #fields: (theirs: Theirs) => Fields

  constructor(
    first: { saved: Fields; draft?: Fields },
    server: { put: (written: Fields) => Promise<unknown>; get: (written: Fields) => Promise<Theirs>; fields: (theirs: Theirs) => Fields },
  ) {
    this.saved = first.saved
    this.draft = structuredClone(first.draft ?? first.saved)
    this.#put = server.put
    this.#get = server.get
    this.#fields = server.fields
  }

  get dirty(): boolean {
    return JSON.stringify(this.draft) !== JSON.stringify(this.saved)
  }

  /** Says whether it was kept. */
  async save(): Promise<boolean> {
    let done = false
    await this.asking.run(async () => {
      const written = $state.snapshot(this.draft) as Fields
      try {
        await this.#put(written)
        done = true
        this.saved = written
        this.draft = structuredClone(written)
      } catch (error) {
        if (!(error instanceof Refusal && error.reason === 'changed')) throw error
        this.theirs = await this.#get(written)
      }
    })
    return done
  }

  keepMine(): Promise<boolean> {
    if (!this.theirs) return Promise.resolve(false)
    this.draft.version = this.theirs.version
    this.theirs = undefined
    return this.save()
  }

  takeTheirs(): void {
    if (!this.theirs) return
    this.saved = this.#fields(this.theirs)
    this.draft = structuredClone(this.saved)
    this.theirs = undefined
  }

  /** Removes what is on the server, leaving nothing to keep from being lost. */
  async remove(remove: () => Promise<unknown>): Promise<boolean> {
    const done = await this.asking.run(remove)
    if (done) this.draft = structuredClone(this.saved)
    return done
  }
}
