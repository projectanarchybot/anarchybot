import type { Agent, AgentUsage } from '../lib/protocol'

/** One line of the table: an agent, or all the deleted ones together. */
export type Row = Omit<AgentUsage, 'agentId'> & { agent?: Agent }

export function rows(usage: AgentUsage[], agentOf: (id: string) => Agent): Row[] {
  const present: Row[] = []
  let deleted: Row | undefined
  for (const { agentId, ...one } of usage) {
    const agent = agentOf(agentId)
    if (!agent.removed) present.push({ ...one, agent })
    else if (deleted) {
      deleted.turns += one.turns
      deleted.tookMs += one.tookMs
      deleted.spentUsd += one.spentUsd
      deleted.estimated ||= one.estimated
    } else {
      // Their limits no longer hold anyone.
      const { limitUsd: _, ...sum } = one
      deleted = sum
    }
  }
  return deleted ? [...present, deleted] : present
}

/** How much of its own limit a line used, from 0 up. */
export const share = ({ spentUsd, limitUsd }: Row): number | undefined => (limitUsd ? spentUsd / limitUsd : undefined)
