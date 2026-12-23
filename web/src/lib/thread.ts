import { startOfDay } from './format'
import type { Call, ModelChange } from './protocol'

export type Row<T> = { message: T; call?: undefined } | { call: Call; message?: undefined }

/**
 * A conversation with its calls: the card of each stands where the call began, and what was said in it is under the card
 * only when it is open.
 */
export function thread<T extends { at: number }>(messages: T[], calls: Call[], open: ReadonlySet<string>, hasOlder: boolean): Row<T>[] {
  const oldest = messages[0]?.at ?? 0
  // One that began and ended before what was loaded comes with it.
  const waiting = hasOlder ? calls.filter((call) => call.endedAt >= oldest) : calls.slice()
  const rows: Row<T>[] = []
  let next = 0
  for (const message of messages) {
    while (next < waiting.length && waiting[next]!.startedAt <= message.at) rows.push({ call: waiting[next++]! })
    const folded = waiting.slice(0, next).some((call) => message.at <= call.endedAt && !open.has(call.id))
    if (!folded) rows.push({ message })
  }
  return rows.concat(waiting.slice(next).map((call) => ({ call })))
}

/**
 * The messages that begin a day, and the answers that end what a routine asked for, by the name of
 * the routine. With older ones still to come, the first loaded may be of a day already begun.
 */
export function marks(messages: { id: string; at: number; agentId?: string; routine?: string }[], hasOlder: boolean, changes: ModelChange[] = []) {
  const days = new Set<string>()
  const ended = new Map<string, string>()
  // Under the last message said before each, when that one was loaded; '' is before the first of all.
  const models = new Map<string, ModelChange[]>()
  for (const change of changes) {
    const under = messages.findLast((message) => message.at <= change.at)?.id ?? (hasOlder ? undefined : '')
    if (under !== undefined) models.set(under, [...(models.get(under) ?? []), change])
  }
  let day = hasOlder && messages[0] ? startOfDay(messages[0].at) : undefined
  let routine: string | undefined
  messages.forEach((message, index) => {
    const own = startOfDay(message.at)
    if (own !== day) days.add(message.id)
    day = own
    if (message.agentId === undefined) routine = message.routine
    else if (routine !== undefined && messages[index + 1]?.agentId === undefined) ended.set(message.id, routine)
  })
  return { days, ended, models }
}
