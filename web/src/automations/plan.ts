/** What an automation is made of on the screen, and how a new one starts. */
import type { AgentColor, Automation, AutomationEvent, AutomationPlan } from '../lib/protocol'
import { t } from '../lib/page-texts'

export type Field = keyof NonNullable<AutomationPlan['with']>

/** What each event may be asked to carry, the server's table. The first is part of its sentence from the start. */
export const FIELDS: Record<AutomationEvent, readonly Field[]> = {
  item_made: ['kind', 'list'],
  item_done: ['kind', 'list'],
  item_due: ['kind', 'list'],
  item_late: ['kind', 'list', 'after'],
  file_arrived: ['type'],
  bot_done: ['bot'],
  bot_failed: ['bot'],
  bot_waits: ['bot', 'after'],
  event_soon: ['calendar', 'before'],
  event_changed: ['calendar'],
  mail_arrived: ['from', 'subject', 'account'],
  call: [],
  telegram: [],
}

/** A newer server may send an event this screen does not know. */
export const known = (event: string): event is AutomationEvent => Object.hasOwn(FIELDS, event)

/** What the person decides, without what the server tells about it. */
export function planOf({ id, name, event, with: filters, onlyIf, steps, ask, on }: Automation): AutomationPlan {
  return { id, name, event, ...(filters && { with: filters }), ...(onlyIf && { onlyIf }), steps, ask, on }
}

export function newPlan(id: string, agentId: string): AutomationPlan {
  return { id, name: '', event: 'mail_arrived', steps: [{ agentId, task: '', wait: false }], ask: 'outside', on: true }
}

/** One offered ready, of one bot and one step, from the words of the screen. */
export function readyPlan(
  id: string,
  agentId: string,
  event: AutomationEvent,
  words: { name: string; task: string; condition?: string },
  filters?: AutomationPlan['with'],
): AutomationPlan {
  return {
    ...newPlan(id, agentId),
    name: words.name,
    event,
    ...(filters && { with: filters }),
    ...(words.condition && { onlyIf: { kind: 'sentence', text: words.condition } as const }),
    steps: [{ agentId, task: words.task, wait: false }],
  }
}

/** The three ready ones, in the order of their words. */
const EXAMPLES: readonly { event: AutomationEvent; color: AgentColor; filters?: AutomationPlan['with'] }[] = [
  { event: 'telegram', color: 'pink' },
  { event: 'event_changed', color: 'violet' },
  { event: 'item_made', color: 'blue', filters: { kind: 'bill' } },
]

/** An example has no bot by itself: `agentId` is the one the person chose, where one was chosen already. */
export function examples(id: string, agentId = ''): { plan: AutomationPlan; color: AgentColor; does: string }[] {
  return EXAMPLES.map(({ event, color, filters }, at) => {
    const words = t.automations.examples[at]!
    return { color, does: words.does, plan: readyPlan(id, agentId, event, { ...words, task: words.does }, filters) }
  })
}
