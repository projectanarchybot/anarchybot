import type { AgentColor, AgentShape, Manner, Subject } from '../../lib/protocol'
import { newId } from '../../lib/route'
import { remembered } from '../../lib/storage'

/** What was filled of the first use, kept on this device so that loading again goes on from there. */
export type Draft = {
  step: 1 | 2 | 3
  name: string
  shape: AgentShape
  color: AgentColor
  manner: Manner
  callsMe: string
  subjects: Subject[]
  /** Made once, so that asking again after a lost answer makes nothing twice. */
  ids: { agent: string; conversation: string; message: string; routine: string }
}

const KEPT = 'anarchy.welcome'

export function draftKept(): Draft {
  const fresh: Draft = {
    step: 1,
    name: '',
    shape: 'bowl',
    color: 'violet',
    manner: 'close',
    callsMe: '',
    subjects: [],
    ids: { agent: newId(), conversation: newId(), message: newId(), routine: newId() },
  }
  try {
    return { ...fresh, ...(JSON.parse(remembered.read(KEPT) ?? '{}') as Partial<Draft>) }
  } catch {
    return fresh
  }
}

export const keepDraft = (draft: Draft): void => remembered.write(KEPT, JSON.stringify(draft))
export const forgetDraft = (): void => remembered.write(KEPT)
