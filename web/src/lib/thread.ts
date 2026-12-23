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
