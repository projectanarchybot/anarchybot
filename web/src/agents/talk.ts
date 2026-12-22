import type { Persona } from '../lib/protocol'

/** The three ways of talking the screen offers, each a choice of manner and length. */
export const TALKS = {
  short: { manner: 'direct', length: 'short' },
  explained: { manner: 'close', length: 'complete' },
  warm: { manner: 'close', length: 'medium' },
} as const satisfies Record<string, Pick<Persona, 'manner' | 'length'>>

export type Talk = keyof typeof TALKS

export const TALK_NAMES = Object.keys(TALKS) as Talk[]

export const talkOf = ({ length }: Persona): Talk => (length === 'short' ? 'short' : length === 'complete' ? 'explained' : 'warm')
