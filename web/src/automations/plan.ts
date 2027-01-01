/** What an automation is made of on the screen, and how a new one starts. */
import type { AgentColor, Automation, AutomationEvent, AutomationPlan } from '../lib/protocol'
import { t } from '../lib/page-texts'
import type { IconSource } from '../ui/icons'
import { more } from '../ui/moreIcons'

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
  quiet: ['after', 'bot'],
  event_soon: ['calendar', 'before'],
  event_changed: ['calendar'],
  mail_arrived: ['from', 'subject', 'account'],
  call: [],
  telegram: [],
  page_changed: ['watch'],
  price_under: ['watch', 'under'],
  spent_over: ['over'],
  meeting_ended: [],
  place: ['place', 'moved'],
  notice_arrived: ['app', 'words'],
}

/** What draws each event where it is chosen. */
export const LOOKS: Record<AutomationEvent, { icon: IconSource; color: AgentColor }> = {
  mail_arrived: { icon: 'mail', color: 'blue' },
  file_arrived: { icon: more.fileText, color: 'violet' },
  item_made: { icon: 'squarePen', color: 'green' },
  item_done: { icon: 'listChecks', color: 'green' },
  item_due: { icon: 'alarmClock', color: 'yellow' },
  item_late: { icon: 'clock', color: 'pink' },
  bot_done: { icon: 'messageCircle', color: 'green' },
  bot_failed: { icon: more.triangleAlert, color: 'orange' },
  bot_waits: { icon: 'hand', color: 'yellow' },
  quiet: { icon: 'messageCircle', color: 'green' },
  event_soon: { icon: 'calendarClock', color: 'violet' },
  event_changed: { icon: 'calendar', color: 'violet' },
  call: { icon: 'plug', color: 'blue' },
  telegram: { icon: 'send', color: 'blue' },
  page_changed: { icon: 'globe', color: 'blue' },
  price_under: { icon: 'shoppingBasket', color: 'yellow' },
  spent_over: { icon: 'wallet', color: 'green' },
  meeting_ended: { icon: more.messages, color: 'violet' },
  place: { icon: more.mapPin, color: 'orange' },
  notice_arrived: { icon: 'bell', color: 'pink' },
}

/** The drawing of the block that says when: of the newer events, their own. */
export function blockOf(event: AutomationEvent): { icon: IconSource; color: AgentColor } {
  if (['page_changed', 'price_under', 'spent_over', 'meeting_ended', 'place', 'notice_arrived'].includes(event)) return LOOKS[event]
  return { icon: event === 'mail_arrived' ? 'mail' : 'zap', color: 'orange' }
}

/** Whether its not happening can be waited for. */
export const missable = (event: string): event is keyof typeof t.automations.missed => Object.hasOwn(t.automations.missed, event)

/** A newer server may send an event this screen does not know. */
export const known = (event: string): event is AutomationEvent => Object.hasOwn(FIELDS, event)

/** What the person decides, without what the server tells about it. */
export function planOf({ id, name, event, with: filters, onlyIf, missing, gather, steps, ask, on }: Automation): AutomationPlan {
  return { id, name, event, ...(filters && { with: filters }), ...(onlyIf && { onlyIf }), ...(missing && { missing }), ...(gather && { gather }), steps, ask, on }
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
