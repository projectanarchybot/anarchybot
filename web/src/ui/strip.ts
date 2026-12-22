import type { Agent } from '../lib/protocol'

/** One step of a strip. Without an agent, it is the person's. */
export type StripItem = {
  agent?: Agent
  label: string
  sub: string
  state: 'done' | 'now' | 'later'
  /** The step waits for the person. */
  waiting?: boolean
  /** Since when it is being done, to tell for how long. */
  since?: number
}
