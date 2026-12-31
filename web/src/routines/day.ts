/** The line of the day: which routines have an hour today, and where each one is drawn on it. */
import { daysBetween } from '../lib/format'
import type { Routine, When } from '../lib/protocol'
import type { BotState } from '../lib/state'

export type Moment = { id: string; name: string; agentId: string; minutes: number; state: BotState }

/** Where the line begins, unless something comes earlier, and where it ends. */
const BEGINS = 6 * 60
const ENDS = 24 * 60
const MARGIN = 20
/** The room of one name and its bot, and the narrowest the line is drawn. */
export const SLOT = 150
const NARROWEST = 640

export const minutesOf = (at: number): number => new Date(at).getHours() * 60 + new Date(at).getMinutes()

/** The hours of a routine that runs by the clock, the first and the others. */
export const timesOf = ({ at, also = [] }: Extract<When, { kind: 'clock' }>): string[] => [at, ...also]

export function runsOn(when: When, date: Date): boolean {
  if (when.kind !== 'clock') return false
  if (when.monthDay === undefined) return when.days.includes(((date.getDay() + 6) % 7) + 1)
  // Past the end of the month means its last day.
  const last = new Date(date.getFullYear(), date.getMonth() + 1, 0).getDate()
  return date.getDate() === Math.min(when.monthDay, last)
}

export function stateOf({ runs: [latest] }: Routine, now: number): BotState {
  if (latest?.status === 'running' || latest?.status === 'queued') return 'working'
  return latest?.status === 'done' && daysBetween(latest.at, now) === 0 ? 'done' : 'resting'
}

/** Those that are on and have an hour today, the earliest first. */
export function today(routines: Routine[], now: number): Moment[] {
  const date = new Date(now)
  return routines
    .flatMap((routine) => {
      const { id, name, agentId, when, on } = routine
      if (!on || when.kind !== 'clock' || !runsOn(when, date)) return []
      return timesOf(when).map((time) => {
        const [hours = 0, minutes = 0] = time.split(':').map(Number)
        return { id, name, agentId, minutes: hours * 60 + minutes, state: stateOf(routine, now) }
      })
    })
    .toSorted((a, b) => a.minutes - b.minutes)
}

export type Placed = Moment & { x: number; above: boolean }

/**
 * Sides are taken in turn going away from now, above first, so that neighbours do not meet; two
 * that still would on one side are pushed apart, and the line grows to hold them.
 */
export function arrange(moments: Moment[], now: number, room: number): { placed: Placed[]; width: number; x: (minutes: number) => number } {
  const begins = Math.min(BEGINS, ...moments.map((one) => Math.floor(one.minutes / 60) * 60))
  const width = Math.max(room, NARROWEST, Math.ceil(moments.length / 2) * SLOT)
  const x = (minutes: number) => MARGIN + ((Math.max(minutes, begins) - begins) / (ENDS - begins)) * (width - MARGIN)
  const past = moments.filter((one) => one.minutes <= now).length
  const sides = moments.map((_, index) => (index < past ? past - 1 - index : index - past) % 2 === 0)
  const placed: Placed[] = moments.map((one, index) => ({ ...one, above: sides[index]!, x: x(one.minutes) }))
  for (const above of [true, false]) {
    const row = placed.filter((one) => one.above === above)
    let from = SLOT / 2
    for (const one of row) {
      one.x = Math.max(one.x, from)
      from = one.x + SLOT
    }
    let to = width - SLOT / 2
    for (const one of row.toReversed()) {
      one.x = Math.min(one.x, to)
      to = one.x - SLOT
    }
  }
  return { placed, width, x }
}
