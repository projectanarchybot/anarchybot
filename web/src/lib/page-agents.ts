// What is asked of the agents only by what opens later, so that the first screen does not download
// it.
import { ALONE, choosable, COLORS, SHAPES } from './agents'
import { t } from './page-texts'
import type { Agent, Engine, ModelOffer, Profile, Workspace } from './protocol'
import { engineName, engineNames } from './texts'

/** Most of the time it is the same people again. */
export function latestTeam({ agents, conversations }: Workspace): string[] {
  const here = choosable(agents).map((agent) => agent.id)
  const again = (conversations[0]?.agentIds ?? []).filter((id) => here.includes(id))
  return again.length > 0 ? again : here.slice(0, 1)
}

/** The names of these agents that are still on the team: one that left is not named at all. */
export function namesOf(agents: Pick<Agent, 'id' | 'name' | 'removed'>[], ids: string[]): string[] {
  return ids.flatMap((id) => agents.find((agent) => agent.id === id && !agent.removed)?.name ?? [])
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
    [one.name, one.role, one.instructions, one.engine, one.model, one.effort, one.folder, one.shape, one.color, one.autonomy, one.limitUsd, one.voice ?? 'eve'],
    [files, commands, web, connectors, skills],
    // The server keeps the list in its own order.
    [delegates, [...calls].sort(), depth, fallback],
  ])
}

/** The levels known here, from the least. One a tool added later goes after them, by its own name. */
const LEVELS = ['low', 'medium', 'high', 'xhigh', 'max']
/** Ways of working above a level, never turned on by themselves, with the level each works at. */
export const MODES: Record<string, string> = { ultracode: 'xhigh', ultra: 'max', persistent: 'max' }

/** The levels and the ways of working a model offers, each set in the order it is shown. */
export function effortsOf({ efforts = [] }: ModelOffer): { levels: string[]; modes: string[] } {
  const rank = (level: string) => (LEVELS.includes(level) ? LEVELS.indexOf(level) : LEVELS.length)
  return {
    levels: efforts.filter((one) => !Object.hasOwn(MODES, one)).toSorted((a, b) => rank(a) - rank(b)),
    modes: Object.keys(MODES).filter((mode) => efforts.includes(mode)),
  }
}

export const effortName = (level: string): string => t.inside.efforts[level] ?? level

/** What the tool says of a model, when it said. */
export function offerOf(workspace: Pick<Workspace, 'models'> | undefined, engine: Engine, model: string): ModelOffer | undefined {
  if (engine === 'acp') return undefined
  return model.startsWith('@') ? ofService(model, workspace) : workspace?.models.offers?.[engine].find((one) => one.id === model)
}

const ofService = (model: string, workspace?: Pick<Workspace, 'models'>): ModelOffer | undefined =>
  workspace?.models.providers?.flatMap((provider) => provider.offers ?? []).find((one) => one.id === model)

/** A model as the person knows it: one of a service is written with the service before it. */
export function modelName(model: string, workspace?: Pick<Workspace, 'models'>): string {
  const { claude = [], codex = [] } = workspace?.models.offers ?? {}
  // Those Claude calls by one word go by it; the others by the name their tool gives them.
  const offer = codex.find((one) => one.id === model) ?? claude.find((one) => one.id === model && one.older) ?? ofService(model, workspace)
  return offer?.name ?? model.replace(/^@[^:]+:/, '')
}

/** What a bot answers with, as it is said: its model, or else the program, and how hard it works. */
export function answersWith(agent: Pick<Agent, 'engine' | 'model' | 'effort'>, workspace?: Pick<Workspace, 'models'>): string {
  const model = modelName(agent.model, workspace) || engineName(agent, workspace)
  return agent.effort ? `${model}, ${effortName(agent.effort).toLowerCase()}` : model
}

export type ModelGroup = { id: string; name: string; own: boolean; options: { engine: Engine; model: string; label: string; older?: boolean }[] }

/** How a model is named among the ones a person does not want to see. */
export const modelKey = ({ engine, model }: { engine: Engine; model: string }): string => `${engine}:${model}`

/** Without the models this person hid, but for the one already in use where the list is shown. */
export function unhidden<G extends ModelGroup>(groups: G[], hidden: string[] = [], inUse?: { engine: Engine; model: string }): G[] {
  if (hidden.length === 0) return groups
  const kept = inUse && modelKey(inUse)
  return groups.flatMap((group) => {
    const options = group.options.filter((one) => !hidden.includes(modelKey(one)) || modelKey(one) === kept)
    return options.length > 0 ? [{ ...group, options }] : []
  })
}

/** Every model a bot may be given, by program, service of models and other tool. */
export function modelGroups({ models }: Workspace): ModelGroup[] {
  const named = (engine: Engine, id: string, names: string[], offers?: ModelOffer[]) =>
    names.map((one) => ({ engine, model: `@${id}:${one}`, label: offers?.find((offer) => offer.id === `@${id}:${one}`)?.name ?? one }))
  return [
    ...(['claude', 'codex'] as const).map((engine) => ({
      id: engine,
      name: engineNames[engine],
      own: true,
      // Until the tool says what it has, the names it is known to take.
      options: models.offers?.[engine].length
        ? models.offers[engine].map(({ id, name, older }) => ({ engine, model: id, label: name, older }))
        : models[engine].map((one) => ({ engine, model: one, label: one })),
    })),
    ...(models.providers ?? []).map(({ id, name, models: all, offers }) => ({ id, name, own: false, options: named('codex', id, all, offers) })),
    ...(models.tools ?? []).map(({ id, name, models: all }) => ({
      id,
      name,
      own: false,
      options: [{ engine: 'acp' as const, model: `@${id}:`, label: t.otherTools.ownChoice }, ...named('acp', id, all)],
    })),
  ]
}
