// What is asked of the agents only by what opens later, so that the first screen does not download
// it.
import { ALONE, choosable, COLORS, SHAPES } from './agents'
import type { Agent, Profile, Workspace } from './protocol'

/** Most of the time it is the same people again. */
export function latestTeam({ agents, conversations }: Workspace): string[] {
  const here = choosable(agents).map((agent) => agent.id)
  const again = (conversations[0]?.agentIds ?? []).filter((id) => here.includes(id))
  return again.length > 0 ? again : here.slice(0, 1)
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
    shape: SHAPES.find((shape) => others.every((agent) => agent.shape !== shape)) ?? 'petals',
    color: COLORS.find((color) => others.every((agent) => agent.color !== color)) ?? 'violet',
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
