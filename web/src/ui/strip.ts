import type { Agent } from '../lib/protocol'

/** One step of a strip. Without an agent, it is the person's. */
export type StripItem = { agent?: Agent; label: string; sub: string; state: 'done' | 'now' | 'later' }
