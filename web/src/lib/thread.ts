import type { Call } from './protocol'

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
