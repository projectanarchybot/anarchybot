/** What each bot may do with a linked service, as the page of the service shows and changes it. */

import type { BotLevel, ServiceLevel } from '../lib/protocol'

export type Chosen = ServiceLevel | 'none'
export const CHOICES = ['none', 'reads', 'asks', 'does'] as const

export const levelOf = (bots: BotLevel[] | undefined, agentId: string): Chosen => bots?.find((one) => one.agentId === agentId)?.level ?? 'none'

/** Only what the person changed: the others stay as they follow their own bot. */
export function changed(bots: BotLevel[] | undefined, chosen: Partial<Record<string, Chosen>>): BotLevel[] {
  return Object.entries(chosen).flatMap(([agentId, level]) => {
    if (level === undefined || level === levelOf(bots, agentId)) return []
    return [level === 'none' ? { agentId } : { agentId, level }]
  })
}
