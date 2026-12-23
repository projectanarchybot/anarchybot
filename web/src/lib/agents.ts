import { DEEPEST, type Agent, type AgentColor, type AgentShape, type Teamwork, type Workspace } from './protocol'

export const SHAPES: readonly AgentShape[] = ['petals', 'arch', 'clover', 'leaf', 'shield', 'burst']
export const COLORS: readonly AgentColor[] = ['violet', 'orange', 'blue', 'green', 'pink', 'yellow']

/** How an agent starts: it asks nobody. */
export const ALONE: Teamwork = { delegates: false, calls: [], depth: DEEPEST }

/** Whether `one` may ask `other` to do something. */
export const calls = ({ team }: Pick<Agent, 'team'>, other: string): boolean =>
  team?.delegates === true && (team.calls.length === 0 || team.calls.includes(other))

/** The agents that can still be chosen or called. */
export const choosable = <One extends Pick<Agent, 'removed'>>(agents: One[]): One[] => agents.filter((agent) => !agent.removed)

/** Of those, the ones the person may change: not the ones only lent to be used. */
export const changeable = <One extends Pick<Agent, 'removed' | 'useOnly'>>(agents: One[]): One[] => choosable(agents).filter((agent) => !agent.useOnly)

/** The conversation that is with this bot alone. */
export const conversationWith = ({ conversations }: Workspace, agentId: string) =>
  conversations.find((one) => one.agentIds.length === 1 && one.agentIds[0] === agentId)

/** What an agent is doing right now, in whichever conversation. The title is only of this project's. */
export function atWork({ live, conversations }: Workspace, agentId: string) {
  for (const { conversationId, activity } of live) {
    if (activity.agentId !== agentId || activity.state !== 'working') continue
    const title = conversations.find((one) => one.id === conversationId)?.title
    return { since: activity.since, step: activity.step, title }
  }
  return undefined
}
