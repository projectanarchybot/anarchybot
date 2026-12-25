// What is asked of the agents only by what opens later, so that the first screen does not download
// it.
import { ALONE, choosable, COLORS, SHAPES } from './agents'
import { t } from './page-texts'
import type { Agent, Engine, Profile, Workspace } from './protocol'
import { engineName, engineNames } from './texts'

/** Most of the time it is the same people again. */
export function latestTeam({ agents, conversations }: Workspace): string[] {
  const here = choosable(agents).map((agent) => agent.id)
  const again = (conversations[0]?.agentIds ?? []).filter((id) => here.includes(id))
  return again.length > 0 ? again : here.slice(0, 1)
}

/** A new agent starts with a look nobody has yet, and asking before what cannot be taken back. */
export function newProfile({ agents, models }: Workspace, name = ''): Profile {
  const others = choosable(agents)
  const { engine, model } = models.newBot ?? { engine: 'claude', model: models.claude[0] ?? '' }
  return {
    name,
    role: '',
    instructions: '',
    engine,
    model,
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

/** Who only says what a bot does gets its role from the first sentence of it. */
export const roleOf = (does: string): string => does.split(/\n|(?<=[.!?])\s/)[0]!.trim().slice(0, 80)

/** Whether there is nothing to save. The order in which fields were filled does not matter. */
export function sameProfile(a: Profile, b: Profile): boolean {
  return written(a) === written(b)
}

function written(one: Profile): string {
  const { files, commands, web, connectors, skills } = one.tools
  const { delegates, calls, depth, fallback } = one.team
  return JSON.stringify([
    [one.name, one.role, one.instructions, one.engine, one.model, one.folder, one.shape, one.color, one.autonomy, one.limitUsd, one.voice ?? 'eve'],
    [files, commands, web, connectors, skills],
    // The server keeps the list in its own order.
    [delegates, [...calls].sort(), depth, fallback],
  ])
}

/** A model as the person knows it: one of a service is written with the service before it. */
export const modelName = (model: string): string => model.replace(/^@[^:]+:/, '')

/** What a bot answers with, as it is said: its model, or else the program. */
export const answersWith = (agent: Pick<Agent, 'engine' | 'model'>, workspace?: Pick<Workspace, 'models'>): string =>
  modelName(agent.model) || engineName(agent, workspace)

export type ModelGroup = { id: string; name: string; own: boolean; options: { engine: Engine; model: string; label: string }[] }

/** Every model a bot may be given, by program, service of models and other tool. */
export function modelGroups({ models }: Workspace): ModelGroup[] {
  const named = (engine: Engine, id: string, names: string[]) => names.map((one) => ({ engine, model: `@${id}:${one}`, label: one }))
  return [
    ...(['claude', 'codex'] as const).map((engine) => ({
      id: engine,
      name: engineNames[engine],
      own: true,
      options: models[engine].map((one) => ({ engine, model: one, label: one })),
    })),
    ...(models.providers ?? []).map(({ id, name, models: all }) => ({ id, name, own: false, options: named('codex', id, all) })),
    ...(models.tools ?? []).map(({ id, name, models: all }) => ({
      id,
      name,
      own: false,
      options: [{ engine: 'acp' as const, model: `@${id}:`, label: t.otherTools.ownChoice }, ...named('acp', id, all)],
    })),
  ]
}
