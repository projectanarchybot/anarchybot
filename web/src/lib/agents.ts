import { DEEPEST, type Agent, type AgentColor, type AgentShape, type Profile, type Teamwork, type Workspace } from './protocol'

export const SHAPES: readonly AgentShape[] = ['domes', 'pinwheel', 'leaf', 'ring', 'bowl']
/** The looks the assistant of a person is chosen from. */
export const FIGURES: readonly { shape: AgentShape; color: AgentColor }[] = [
  { shape: 'bowl', color: 'violet' },
  { shape: 'domes', color: 'orange' },
  { shape: 'pinwheel', color: 'blue' },
  { shape: 'leaf', color: 'green' },
  { shape: 'ring', color: 'violet' },
]

export const COLORS: readonly AgentColor[] = ['orange', 'blue', 'green', 'violet']

/** How an agent starts: it asks nobody. */
export const ALONE: Teamwork = { delegates: false, calls: [], depth: DEEPEST }

/** Whether `one` may ask `other` to do something. */
export const calls = ({ team }: Pick<Agent, 'team'>, other: string): boolean =>
  team?.delegates === true && (team.calls.length === 0 || team.calls.includes(other))

/** The agents that can still be chosen or called. */
export const choosable = <One extends Pick<Agent, 'removed'>>(agents: One[]): One[] => agents.filter((agent) => !agent.removed)

/** Most of the time it is the same people again. */
export function latestTeam({ agents, conversations }: Workspace): string[] {
  const here = choosable(agents).map((agent) => agent.id)
  const again = (conversations[0]?.agentIds ?? []).filter((id) => here.includes(id))
  return again.length > 0 ? again : here.slice(0, 1)
}

/** What an agent is doing right now, in whichever conversation. The title is only of this project's. */
export function atWork({ live, conversations }: Workspace, agentId: string) {
  for (const { conversationId, activity } of live) {
    if (activity.agentId !== agentId || activity.state !== 'working') continue
    const title = conversations.find((one) => one.id === conversationId)?.title
    return { since: activity.since, step: activity.step, title }
  }
  return undefined
}

/** A new agent starts with a look nobody has yet, and asking before what cannot be taken back. */
export function newProfile({ agents, models }: Workspace, name = ''): Profile {
  const others = choosable(agents)
  return {
    name,
    role: '',
    instructions: '',
    engine: 'claude',
    model: models.claude[0] ?? '',
    shape: SHAPES.find((shape) => others.every((agent) => agent.shape !== shape)) ?? 'domes',
    color: COLORS.find((color) => others.every((agent) => agent.color !== color)) ?? 'orange',
    autonomy: 'ask',
    tools: { files: true, commands: true, web: false, browser: false, connectors: [], skills: [] },
    team: ALONE,
  }
}

export type NameProblem = 'missing' | 'letters' | 'taken'

/** An agent is called with `@name`, so the name is one word that no other agent has. */
export function nameProblem(name: string, agents: Pick<Agent, 'id' | 'name' | 'removed'>[], ownId: string): NameProblem | undefined {
  if (name === '') return 'missing'
  if (!/^[\p{L}\p{N}_-]+$/u.test(name)) return 'letters'
  const lower = name.toLowerCase()
  return choosable(agents).some((other) => other.id !== ownId && other.name.toLowerCase() === lower) ? 'taken' : undefined
}

/** Whether there is nothing to save. The order in which fields were filled does not matter. */
export function sameProfile(a: Profile, b: Profile): boolean {
  return written(a) === written(b)
}

function written(one: Profile): string {
  const { files, commands, web, connectors, skills } = one.tools
  const { delegates, calls, depth, fallback } = one.team
  return JSON.stringify([
    [one.name, one.role, one.instructions, one.engine, one.model, one.folder, one.shape, one.color, one.autonomy, one.limitUsd],
    [files, commands, web, connectors, skills],
    // The server keeps the list in its own order.
    [delegates, [...calls].sort(), depth, fallback],
  ])
}

/** A model as the person knows it: one of a service is written with the service before it. */
export const modelName = (model: string): string => model.replace(/^@[^:]+:/, '')
