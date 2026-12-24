import { timeOfDay } from '../lib/format'
import { capitalized, dayOf, priceOf } from '../lib/page-format'
import { t } from '../lib/page-texts'
import type { AutomationRun, RunEntry } from '../lib/protocol'

export const moment = (at: number, now: number): string => t.automations.moment(dayOf(at, now), timeOfDay(at))

export function reasonOf({ reason }: AutomationRun, engine: string): string {
  // Only the reasons that have words of their own: what a tool said by itself is in the conversation.
  if (!reason || reason === 'other' || reason === 'off') return t.automations.unknownReason
  return t.pill.failure[reason](engine)
}

/** What a run did, as the list of all that bots did says it. */
export function didWhat({ kind, title, amount }: RunEntry): string {
  const named = amount ? priceOf(amount) : title
  return t.deeds.kinds[kind]?.(named) ?? named
}

/** What taking one thing back does. */
export function goesBack({ kind, title, itemKind, amount }: RunEntry): string {
  const words = t.automations
  const thing = itemKind === undefined ? undefined : words.things[itemKind]
  const what = itemKind === 'expense' && amount ? words.spentOf(priceOf(amount)) : thing ? `${thing} “${title}”` : title
  return capitalized(words.goes[kind]?.(what) ?? what)
}
