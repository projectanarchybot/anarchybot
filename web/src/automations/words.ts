import { timeOfDay } from '../lib/format'
import { dayOf } from '../lib/page-format'
import { t } from '../lib/page-texts'
import type { AutomationRun } from '../lib/protocol'

export const moment = (at: number, now: number): string => t.automations.moment(dayOf(at, now), timeOfDay(at))

export function reasonOf({ reason }: AutomationRun, engine: string): string {
  // Only the reasons that have words of their own: what a tool said by itself, or what else a
  // reason names, is in the conversation.
  if (!reason || reason === 'other' || reason === 'off' || reason === 'overtime' || reason === 'repeating')
    return t.automations.unknownReason
  return t.pill.failure[reason](engine)
}
