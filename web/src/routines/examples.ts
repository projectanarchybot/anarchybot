/** The routines offered ready. Their names and tasks are words of the screen. */
import { choosable } from '../lib/agents'
import type { Agent, AgentColor, RoutinePlan, When, Workspace } from '../lib/protocol'
import { t } from '../lib/page-texts'
import { newPlan } from './plan'

type Key = keyof typeof t.routinesPage.examples

const EVERY_DAY = [1, 2, 3, 4, 5, 6, 7]
export const at = (time: string, days = EVERY_DAY): When => ({ kind: 'clock', days, at: time })

/** `color` is of the bot that suits it, when the team has one so; the first bot does it otherwise. */
export const ROUTINE_EXAMPLES: { key: Key; color: AgentColor; when: When }[] = [
  { key: 'morning', color: 'violet', when: at('07:00') },
  { key: 'month', color: 'blue', when: { kind: 'clock', days: [], at: '18:00', monthDay: 31 } },
  { key: 'menu', color: 'pink', when: at('18:00', [7]) },
  { key: 'mail', color: 'green', when: at('08:00', [1, 2, 3, 4, 5]) },
  { key: 'bills', color: 'blue', when: at('12:00') },
  { key: 'night', color: 'orange', when: at('21:00') },
]

/** How many are shown before all are asked for. */
export const SHOWN_EXAMPLES = 3

export function suited(agents: Agent[], color: AgentColor): Agent | undefined {
  const bots = choosable(agents)
  return bots.find((one) => one.color === color) ?? bots[0]
}

export function fromExample(workspace: Workspace, key: Key, id: string): RoutinePlan {
  const { color, when } = ROUTINE_EXAMPLES.find((one) => one.key === key)!
  return { ...newPlan(workspace, id), ...t.routinesPage.examples[key], when, agentId: suited(workspace.agents, color)?.id ?? '' }
}
