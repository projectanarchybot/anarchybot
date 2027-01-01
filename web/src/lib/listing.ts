/**
 * The list of conversations, put together from what the server tells of it: all of it at once, or
 * first what the first screen shows and then the rest, a part for each time it is asked.
 */
import type { ConversationSummary, Workspace } from './protocol'

/** What the screen is to show, and whether to ask for the next part. */
export type Told = { workspace: Workspace; ask: boolean }

export class Listing {
  #kept: Workspace | undefined
  /** While parts are to come, every conversation told since the first of them. */
  #told: Set<string> | undefined
  /** Those of the latest workspace, newer than what a part prepared before it says. */
  #top = new Set<string>()
  #asking = false

  /** The connection fell: what was asked will not come. */
  again(): void {
    this.#told = undefined
    this.#asking = false
  }

  workspace(next: Workspace): Told {
    if (!next.rest) {
      this.again()
      this.#kept = next
      return { workspace: next, ask: false }
    }
    const same = this.#kept?.project?.id === next.project?.id
    if (!same) this.#told = undefined
    this.#top = new Set(next.conversations.map((one) => one.id))
    const told = (this.#told ??= new Set())
    for (const id of this.#top) told.add(id)
    // What was on screen and is older than what came stays until all is told again.
    const older = same ? this.#kept!.conversations.filter((one) => !this.#top.has(one.id) && (one.updatedAt ?? 0) <= (next.cut ?? 0)) : []
    const ask = !this.#asking
    this.#asking = true
    return { workspace: this.#keep(next, [...next.conversations, ...older]), ask }
  }

  /** Nothing when no part was awaited. */
  listed(conversations: ConversationSummary[], rest: number): Told | undefined {
    const told = this.#told
    if (!this.#kept || !told) return undefined
    const fresh = conversations.filter((one) => !this.#top.has(one.id))
    const replaced = new Set(fresh.map((one) => one.id))
    for (const id of replaced) told.add(id)
    let all = [...this.#kept.conversations.filter((one) => !replaced.has(one.id)), ...fresh]
    if (rest === 0) {
      all = all.filter((one) => told.has(one.id))
      this.again()
    }
    return { workspace: this.#keep(this.#kept, all), ask: rest > 0 }
  }

  #keep(workspace: Workspace, conversations: ConversationSummary[]): Workspace {
    return (this.#kept = { ...workspace, conversations: conversations.sort((a, b) => (b.updatedAt ?? 0) - (a.updatedAt ?? 0)) })
  }
}
