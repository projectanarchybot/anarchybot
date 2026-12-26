/** Leaving for the site of the account, and what waits for the page to come back from it. */
import type { Question, Sensitive } from '../lib/protocol'
import { ofTheTab } from '../lib/storage'

/** A command that asks whether the person is there. The one of leaving is written beside the one of joining. */
export type Proven = Extract<Question, { type: Exclude<Sensitive, 'leaveAccount'> }> | { type: 'leaveAccount' }

type Waiting = {
  /** The address of the screen that was left. */
  from: string
  /** Done once the site says it is the person. */
  command?: Proven
}

const KEPT = 'site'

export function toSite(url: string, command?: Proven): void {
  ofTheTab.write(KEPT, JSON.stringify({ from: location.hash, command } satisfies Waiting))
  location.assign(url)
}

/** Once: what was kept is forgotten as it is read. */
export function takeWaiting(): Waiting {
  const kept = ofTheTab.read(KEPT)
  ofTheTab.write(KEPT)
  return kept ? (JSON.parse(kept) as Waiting) : { from: '#/' }
}
