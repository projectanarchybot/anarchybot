import type { Agent } from './protocol'

export type Mention = { start: number; query: string }

/** Where the text field points a screen reader to while the arrows move in the list of who to call. */
export const optionId = (agentId: string): string => `call-${agentId}`
/** Stands for everyone among the ids of the agents, which are never this. */
export const EVERYONE_ID = '@'

/** What is being typed after an @, right before the caret. An e-mail address is not a call. */
export function mentionAt(text: string, caret: number): Mention | undefined {
  const query = /(?<![\p{L}\p{N}_.-])@([\p{L}\p{N}_-]*)$/u.exec(text.slice(0, caret))?.[1]
  return query === undefined ? undefined : { start: caret - query.length - 1, query }
}

/**
 * The calls already whole in what is being written. Undefined while it is too early to know who is meant, because nothing
 * was written yet or the first call is still being chosen.
 */
export function callsIn(text: string): string | undefined {
  if (/^\s*(?:@\S*)?$/.test(text)) return undefined
  return (text.match(/(?<![\p{L}\p{N}_.-])@[\p{L}\p{N}_-]+(?![\p{L}\p{N}_-]|$)/gu) ?? []).join(' ')
}

/** The bots whose whole name is called in what is written. */
export function called(agents: Agent[], text: string): Agent[] {
  const escaped = (name: string) => name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  return agents.filter((agent) =>
    new RegExp(`(?<![\\p{L}\\p{N}_.-])@${escaped(agent.name)}(?![\\p{L}\\p{N}_-])`, 'u').test(text),
  )
}

/** Who can still be meant, those already in the conversation first. Nobody is left to choose once the name is whole. */
export function choices(agents: Agent[], presentIds: string[], query: string): Agent[] | 'whole' {
  const wanted = plain(query)
  const found = agents.filter((agent) => !agent.removed && plain(agent.name).startsWith(wanted))
  if (found.length === 1 && plain(found[0]!.name) === wanted) return 'whole'
  const isPresent = (agent: Agent) => presentIds.includes(agent.id)
  return [...found.filter(isPresent), ...found.filter((agent) => !isPresent(agent))]
}

/**
 * Whether the row that calls everyone is offered for what was typed, which takes a group: more than one bot in the
 * conversation. A bot of the same name is called by it instead. `'whole'` once the word is written out.
 */
export function offersEveryone(agents: Agent[], presentIds: string[], query: string, everyone: string): boolean | 'whole' {
  const there = agents.filter((agent) => !agent.removed)
  const taken = there.some((agent) => plain(agent.name) === everyone)
  if (there.filter((agent) => presentIds.includes(agent.id)).length < 2 || taken || !everyone.startsWith(plain(query))) return false
  return plain(query) === everyone ? 'whole' : true
}

/** Without accents nor capitals, to compare what was typed. */
export const plain = (text: string): string => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()
