/** The bots of a team while the person decides it, before any of them is made. */
import { COLORS, SHAPES, choosable } from '../lib/agents'
import type { AgentColor, AgentShape, Profile, ReadyTeam, Workspace } from '../lib/protocol'
import { newId } from '../lib/route'
import { teamWords } from './words'

export type Row = {
  id: string
  /** Which bot of the ready team it is, when it is one. */
  area: string | null
  name: string
  /** What it looks after. */
  role: string
  /** What it does, in a line. */
  does: string
  /** What it is told, when it is more than that line. */
  instructions?: string
  shape: AgentShape
  color: AgentColor
  on: boolean
}

/** `name`, or else the first of `name2`, `name3`... that no other has: a name is one word. */
export function freeName(name: string, taken: Set<string>): string {
  let said = name
  for (let next = 2; taken.has(said.toLowerCase()); next += 1) said = `${name}${next}`
  return said
}

export const namesIn = (workspace: Workspace, rows: Row[] = []): Set<string> =>
  new Set([...choosable(workspace.agents), ...rows].map((one) => one.name.toLowerCase()))

export function readyRows(team: ReadyTeam, workspace: Workspace): Row[] {
  const words = teamWords(team.key)
  const taken = namesIn(workspace)
  return team.bots.map((bot) => {
    const { name, area, does } = words.bots[bot.key]!
    const free = freeName(name, taken)
    taken.add(free.toLowerCase())
    return { id: newId(), area: bot.key, name: free, role: area, does, shape: bot.shape, color: bot.color, on: bot.on }
  })
}

/** Those the main bot proposed, each with a body and a colour of its own. */
export function proposedRows(profiles: Profile[], workspace: Workspace): Row[] {
  const taken = namesIn(workspace)
  return profiles.map((profile, at) => {
    const name = freeName(profile.name, taken)
    taken.add(name.toLowerCase())
    const [does = ''] = profile.instructions.split('\n')
    return { id: newId(), area: null, name, role: profile.role, does, instructions: profile.instructions, shape: SHAPES[at % SHAPES.length]!, color: COLORS[at % COLORS.length]!, on: true }
  })
}
