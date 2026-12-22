import { startOfDay } from '../lib/format'
import type { ConversationSummary, Routine, Run } from '../lib/protocol'

/** One line of the day. */
export type Entry = {
  id: string
  at: number
  title: string
  from: 'routine' | 'conversation'
  state: 'done' | 'failed' | 'coming'
  conversationId?: string
}

/** A run still going, or waiting, shows by itself; one the person stopped is not told again. */
const ENDED: Partial<Record<Run['status'], Entry['state']>> = { done: 'done', failed: 'failed', limit: 'failed' }

/**
 * What ended today and what is still to come, each in the order of the clock. `working` are the
 * conversations where someone is at work right now, which show between the two.
 */
export function today(
  routines: Routine[],
  conversations: ConversationSummary[],
  working: ReadonlySet<string>,
  now: number,
): { ended: Entry[]; coming: Entry[] } {
  const start = startOfDay(now)
  const isToday = (at: number) => startOfDay(at) === start
  const ended: Entry[] = []
  const coming: Entry[] = []
  const ofRoutines = new Set<string>()
  for (const routine of routines) {
    const line = { title: routine.name, from: 'routine' } as const
    if (routine.conversationId) ofRoutines.add(routine.conversationId)
    for (const { at, status, conversationId } of routine.runs) {
      ofRoutines.add(conversationId)
      const state = ENDED[status]
      if (state && isToday(at)) ended.push({ ...line, id: `${routine.id} ${at}`, at, state, conversationId })
    }
    const { next, on } = routine
    if (on && !routine.off && next !== undefined && next > now && isToday(next)) {
      coming.push({ ...line, id: `${routine.id} next`, at: next, state: 'coming' })
    }
  }
  for (const { id, title, updatedAt, waiting } of conversations) {
    if (updatedAt === undefined || !isToday(updatedAt) || working.has(id) || ofRoutines.has(id) || waiting) continue
    ended.push({ id, at: updatedAt, title, from: 'conversation', state: 'done', conversationId: id })
  }
  const byClock = (a: Entry, b: Entry) => a.at - b.at
  return { ended: ended.sort(byClock), coming: coming.sort(byClock) }
}
