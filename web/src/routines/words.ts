import { daysBetween, list, timeOfDay } from '../lib/format'
import { minutesUntil } from '../lib/page-format'
import type { Routine, When } from '../lib/protocol'
import { t } from '../lib/page-texts'

const HOUR = 60

/** 2024 began on a Monday, so the day of January is the day of the week. */
const weekday = (style: 'long' | 'short' | 'narrow') => {
  const format = new Intl.DateTimeFormat(t.language, { weekday: style })
  return (day: number): string => format.format(new Date(2024, 0, day))
}
/** Without the "-feira" of the Portuguese names. */
const longName = weekday('long')
export const dayName = (day: number): string => longName(day).replace('-feira', '')
export const dayLetter = weekday('narrow')
const shortName = weekday('short')
const date = new Intl.DateTimeFormat(t.language, { day: 'numeric', month: 'short' })
const longDate = new Intl.DateTimeFormat(t.language, { day: 'numeric', month: 'long' })

const capitalized = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1)

/** When something happened or will: "Hoje, 07:00", "Amanhã, 07:00", "Segunda, 09:00", "3 de jan., 09:00". */
export function moment(at: number, now: number): string {
  const ago = daysBetween(at, now)
  const near: Record<number, string> = { [-1]: t.tomorrow, 0: t.today, 1: t.yesterday }
  const day = near[ago] ?? (Math.abs(ago) < 7 ? dayName(((new Date(at).getDay() + 6) % 7) + 1) : date.format(at))
  return `${capitalized(day)}, ${timeOfDay(at)}`
}

/** How long a bot waits for something to happen, in a few words: "Até hoje", "Até domingo", "Até 15 de janeiro". */
export function waitEnds(until: number, now: number): string {
  const ahead = -daysBetween(until, now)
  const near = ahead === 0 ? t.today : ahead === 1 ? t.tomorrow : ahead < 7 ? dayName(((new Date(until).getDay() + 6) % 7) + 1) : longDate.format(until)
  return t.routinesPage.waitUntil(near)
}

/** "31 de dezembro". */
export const longDay = (at: number): string => longDate.format(at)

/** A time of day as typed, `HH:MM`, without the zero before the hour. */
export const clockTime = (at: string): string => at.replace(/^0/, '')

/** The hours of a routine that runs by the clock, the first and the others. */
export const timesOf = ({ at, also = [] }: Extract<When, { kind: 'clock' }>): string[] => [at, ...also]

export const intervalName = (minutes: number): string =>
  minutes % HOUR === 0 ? t.routinesPage.everyHours(minutes / HOUR) : t.routinesPage.everyMinutes(minutes)

export function describeWhen(when: When): string {
  if (when.kind === 'call') return t.routinesPage.onCall
  if (when.kind === 'every') {
    const { from, to, days = [] } = when
    if (from === undefined || to === undefined) return intervalName(when.minutes)
    const hours = t.routinesPage.between(intervalName(when.minutes), clockTime(from), clockTime(to))
    return days.length === 0 ? hours : `${hours}, ${list(days.map(shortName))}`
  }
  const { days, monthDay } = when
  const time = list(timesOf(when).map(clockTime))
  if (monthDay !== undefined) return t.routinesPage.monthly(monthDay, time)
  if (days.length === 7) return t.routinesPage.everyDay(time)
  if (days.join() === '1,2,3,4,5') return t.routinesPage.weekdays(time)
  const [only] = days
  if (days.length === 1 && only !== undefined) return t.routinesPage.oneDay(dayName(only), only > 5, time)
  return t.routinesPage.someDays(capitalized(list(days.map(shortName))), time)
}

/** "Terça, 22 de dezembro". */
export const todayName = (now: number): string => `${capitalized(dayName(((new Date(now).getDay() + 6) % 7) + 1))}, ${longDate.format(now)}`

/** When it runs, as short as the tag of a card: "Dias úteis, 8:40". */
export function briefWhen(when: When): string {
  if (when.kind === 'every' && when.from !== undefined && when.to !== undefined) {
    return t.routinesPage.briefBetween(intervalName(when.minutes), clockTime(when.from), clockTime(when.to))
  }
  if (when.kind !== 'clock') return describeWhen(when)
  const { days, monthDay } = when
  const on = (): string => {
    if (monthDay !== undefined) return monthDay === 31 ? t.routinesPage.lastDay : t.routinesPage.dayOfMonth(monthDay)
    if (days.length === 7) return t.routinesPage.daily
    if (days.join() === '1,2,3,4,5') return t.routinesPage.workdays
    return capitalized(list(days.map(days.length > 2 ? shortName : dayName)))
  }
  return `${on()}, ${list(timesOf(when).map(clockTime))}`
}

const skippedToday = ({ skippedAt }: Routine, now: number): boolean => skippedAt !== undefined && daysBetween(skippedAt, now) === 0

export type Standing = { text: string; tone: string }

const TONES = { running: 'font-medium text-green-ink', waiting: 'font-medium text-orange-ink', failed: 'font-medium text-red-ink', quiet: 'text-muted' }

/** What a card says of a routine: how it stands now, what the last run gave, or when the next one is. */
export function cardStanding(routine: Routine, now: number): Standing {
  const say = (text: string, tone: keyof typeof TONES = 'quiet'): Standing => ({ text, tone: TONES[tone] })
  if (routine.off) return say(t.routinesPage.offReasons[routine.off])
  const [latest] = routine.runs
  const status = latest?.status
  if (status === 'queued' || status === 'running') return say(t.routinesPage.status[status], 'running')
  if (status === 'waiting' || status === 'paused') return say(t.routinesPage.status[status], 'waiting')
  if (!routine.on) return say(t.routinesPage.paused)
  if (routine.flowPaused) return say(t.routinesPage.flowPaused)
  if (routine.skippedBusy && skippedToday(routine, now)) return say(t.routinesPage.skippedBusy, 'waiting')
  if (skippedToday(routine, now)) return say(t.routinesPage.skippedFull, 'waiting')
  if (status === 'failed' || status === 'limit') return say(t.routinesPage.status[status], 'failed')
  if (status === 'stopped') return say(t.routinesPage.status[status])
  if (latest && daysBetween(latest.at, now) === 0) return say(latest.quiet ? t.routinesPage.quietToday : t.routinesPage.doneToday)
  const { next } = routine
  if (next === undefined) return say(t.routinesPage.waiting)
  if (daysBetween(next, now) !== 0) return say(moment(next, now))
  const minutes = minutesUntil(next, now)
  if (minutes >= 3 * HOUR) return say(capitalized(t.today))
  return say(minutes < HOUR ? t.routinesPage.inMinutes(Math.max(1, minutes)) : t.routinesPage.inHours(Math.floor(minutes / HOUR)))
}

/** What the list says at the end of a row. */
export function standing(routine: Routine, now: number): string {
  if (routine.off) return t.routinesPage.offReasons[routine.off]
  const status = routine.runs[0]?.status
  if (status === 'queued' || status === 'running' || status === 'waiting' || status === 'paused') return t.routinesPage.status[status]
  if (!routine.on) return t.routinesPage.off
  if (routine.flowPaused) return t.routinesPage.flowPaused
  if (skippedToday(routine, now)) return routine.skippedBusy ? t.routinesPage.skippedBusy : t.routinesPage.skippedFull
  return routine.next === undefined ? t.routinesPage.waiting : moment(routine.next, now)
}
