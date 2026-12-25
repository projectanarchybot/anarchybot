import { startOfDay } from './format'
import type { ModelChange } from './protocol'

/** What stands in a conversation as a card with what was said under it: a call, or a meeting that ended. */
export type Span = { id: string; startedAt: number; endedAt: number }

export type Row<T, C> = { message: T; card?: undefined } | { card: C; message?: undefined }

/**
 * A conversation with its cards: each stands where it began, and what was said in it is under the card only when it is
 * open.
 */
export function thread<T extends { at: number }, C extends Span>(messages: T[], cards: C[], open: ReadonlySet<string>, hasOlder: boolean): Row<T, C>[] {
  const oldest = messages[0]?.at ?? 0
  // One that began and ended before what was loaded comes with it.
  const waiting = hasOlder ? cards.filter((card) => card.endedAt >= oldest) : cards.slice()
  const rows: Row<T, C>[] = []
  let next = 0
  for (const message of messages) {
    while (next < waiting.length && waiting[next]!.startedAt <= message.at) rows.push({ card: waiting[next++]! })
    const folded = waiting.slice(0, next).some((card) => message.at <= card.endedAt && !open.has(card.id))
    if (!folded) rows.push({ message })
  }
  return rows.concat(waiting.slice(next).map((card) => ({ card })))
}

export type Group<R> = { id: number; rows: R[] }

/**
 * The rows of a thread in the groups they are drawn in, which `of` says of each. One that says
 * none, as a card, goes with what comes after it, so that nothing above takes it along.
 */
export function grouped<R>(rows: R[], of: (row: R) => number | undefined): Group<R>[] {
  const groups: Group<R>[] = []
  let waiting: R[] = []
  for (const row of rows) {
    waiting.push(row)
    const id = of(row)
    if (id === undefined) continue
    const last = groups.at(-1)
    if (last?.id === id) last.rows.push(...waiting)
    else groups.push({ id, rows: waiting })
    waiting = []
  }
  const last = groups.at(-1)
  if (last) last.rows.push(...waiting)
  else if (waiting.length > 0) groups.push({ id: 0, rows: waiting })
  return groups
}

/** A pause longer than this has the hour said again. */
const PAUSE_MS = 3_600_000

/**
 * The messages that begin a day or come after a pause in one, and the answers that end what a routine asked for, by the name of
 * the routine. With older ones still to come, the first loaded may be of a day already begun.
 */
export function marks(messages: { id: string; at: number; agentId?: string; routine?: string }[], hasOlder: boolean, changes: ModelChange[] = []) {
  const days = new Set<string>()
  const hours = new Set<string>()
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
    else if (index > 0 && message.at - messages[index - 1]!.at > PAUSE_MS) hours.add(message.id)
    day = own
    if (message.agentId === undefined) routine = message.routine
    else if (routine !== undefined && messages[index + 1]?.agentId === undefined) ended.set(message.id, routine)
  })
  return { days, hours, ended, models }
}
