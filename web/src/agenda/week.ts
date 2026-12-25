/** What a week of the calendar is made of, and where each thing of it goes. */
import { startOfDay } from '../lib/format'
import { dateOf } from '../lib/page-format'
import type { Agenda } from '../lib/protocol'

const HOUR = 3_600_000
/** The hours shown when nothing is earlier or later. */
const FIRST_HOUR = 8
const LAST_HOUR = 20

/** Each calendar has one, in the order they were linked. Violet is of the things kept here. */
const CALENDAR_TONES = ['blue', 'orange', 'green', 'pink', 'yellow'] as const
export type Tone = (typeof CALENDAR_TONES)[number] | 'violet'
export const calendarTone = (index: number): Tone => CALENDAR_TONES[index % CALENDAR_TONES.length]!

/** Written whole, for the styles to be found. */
export const TONES: Record<Tone, { block: string; dot: string }> = {
  blue: { block: 'bg-blue-soft text-blue-ink', dot: 'bg-blue' },
  orange: { block: 'bg-orange-soft text-orange-ink', dot: 'bg-orange' },
  green: { block: 'bg-green-soft text-green-ink', dot: 'bg-green' },
  pink: { block: 'bg-pink-soft text-pink-ink', dot: 'bg-pink' },
  yellow: { block: 'bg-yellow-soft text-yellow-ink', dot: 'bg-yellow' },
  violet: { block: 'bg-violet-soft text-violet-ink', dot: 'bg-violet' },
}

/** One thing on the week: an event of a calendar, or a thing of ours with a date. */
export type Entry = {
  id: string
  title: string
  tone: Tone
  startAt: number
  endAt: number
  /** The first and last day, as `YYYY-MM-DD`. */
  day: string
  until: string
  allDay: boolean
  event?: Agenda['events'][number]
  item?: Agenda['items'][number]
}

/** What the server answered, leaving out the calendars the person hid, the earliest first. */
export function entriesOf({ events, items }: Agenda, toneOf: (calendarId: string) => Tone, hidden: ReadonlySet<string>, ours: boolean): Entry[] {
  const ofCalendars = events
    .filter((event) => !hidden.has(event.calendarId))
    .map((event): Entry => ({
      id: event.id,
      title: event.title,
      tone: toneOf(event.calendarId),
      startAt: event.startAt,
      endAt: event.endAt,
      day: event.day ?? dateOf(event.startAt),
      until: event.until ?? event.day ?? dateOf(event.startAt),
      allDay: event.day !== undefined,
      event,
    }))
  const ofOurs = (ours ? items : []).flatMap((item): Entry[] => {
    if (item.day === undefined) return []
    const startAt = item.dueAt ?? new Date(`${item.day}T00:00`).getTime()
    return [
      { id: `item-${item.id}`, title: item.title, tone: 'violet', startAt, endAt: startAt + HOUR, day: item.day, until: item.day, allDay: item.dueAt === undefined, item },
    ]
  })
  return [...ofCalendars, ...ofOurs].sort((a, b) => a.startAt - b.startAt || a.title.localeCompare(b.title))
}

export const onDay = (entry: Entry, day: string): boolean => entry.day <= day && entry.until >= day

/** Monday of the week of an instant, `weeks` later. */
export function mondayOf(at: number, weeks = 0): number {
  const day = new Date(startOfDay(at))
  return day.setDate(day.getDate() - ((day.getDay() + 6) % 7) + 7 * weeks)
}

/** The seven days from a Monday, at midnight. */
export const weekDays = (monday: number): number[] => Array.from({ length: 7 }, (_, index) => new Date(monday).setDate(new Date(monday).getDate() + index))

/** The first of the month of an instant, `months` later. */
export function monthStart(at: number, months = 0): number {
  const day = new Date(startOfDay(at))
  return day.setMonth(day.getMonth() + months, 1)
}

/** The days shown of a month: whole weeks, from the Monday before it begins. */
export function monthDays(first: number): number[] {
  const last = new Date(monthStart(first, 1) - 1).getTime()
  const days: number[] = []
  for (let monday = mondayOf(first); monday <= last; monday = mondayOf(monday, 1)) days.push(...weekDays(monday))
  return days
}

/** The hour of the day of an instant, with its minutes as a fraction. */
export const hourOf = (at: number): number => (at - startOfDay(at)) / HOUR

/** The first and the last hour line needed to hold everything that has an hour. */
export function hourRange(spans: { startAt: number; endAt: number }[]): [number, number] {
  let first = FIRST_HOUR
  let last = LAST_HOUR
  for (const { startAt, endAt } of spans) {
    const start = hourOf(startAt)
    first = Math.min(first, Math.floor(start))
    last = Math.max(last, Math.min(24, Math.ceil(start + (endAt - startAt) / HOUR)))
  }
  return [first, last]
}

export type Placed<One> = One & { lane: number; lanes: number }

/** Those that take the same time stand side by side, sharing the width of the day. */
export function sideBySide<One extends { startAt: number; endAt: number }>(spans: One[]): Placed<One>[] {
  const placed: Placed<One>[] = []
  /** Those that reach one another, and when each lane of theirs is free again. */
  let group: Placed<One>[] = []
  let ends: number[] = []
  const close = () => {
    for (const one of group) one.lanes = ends.length
    group = []
    ends = []
  }
  for (const span of [...spans].sort((a, b) => a.startAt - b.startAt || b.endAt - a.endAt)) {
    if (ends.every((end) => end <= span.startAt)) close()
    const free = ends.findIndex((end) => end <= span.startAt)
    const lane = free < 0 ? ends.length : free
    ends[lane] = Math.max(span.endAt, span.startAt + HOUR / 2)
    const one = { ...span, lane, lanes: 1 }
    group.push(one)
    placed.push(one)
  }
  close()
  return placed
}

export type Proposed = { kind: 'add' | 'change' | 'remove'; title: string; startAt: number; endAt: number; allDay: boolean }

/** What a bot asks to do with an event, out of what the server shows the person of it. */
export function proposalOf(shown = ''): Proposed | undefined {
  const [what = '', title = '', when = ''] = shown.split('\n')
  const times = /^(\d{4}-\d\d-\d\d)(?: (\d\d:\d\d))? to (\d{4}-\d\d-\d\d)(?: (\d\d:\d\d))?$/.exec(when)
  if (!times) return undefined
  const [, from, fromTime, to, toTime] = times
  return {
    kind: what.startsWith('Add') ? 'add' : what.startsWith('Remove') ? 'remove' : 'change',
    title,
    startAt: new Date(`${from}T${fromTime ?? '00:00'}`).getTime(),
    endAt: new Date(`${to}T${toTime ?? '23:59'}`).getTime(),
    allDay: fromTime === undefined,
  }
}
