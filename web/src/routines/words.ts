import { daysBetween, list, timeOfDay } from '../lib/format'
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

const capitalized = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1)

/** When something happened or will: "Hoje, 07:00", "Amanhã, 07:00", "Segunda, 09:00", "3 de jan., 09:00". */
export function moment(at: number, now: number): string {
  const ago = daysBetween(at, now)
  const near: Record<number, string> = { [-1]: t.tomorrow, 0: t.today, 1: t.yesterday }
  const day = near[ago] ?? (Math.abs(ago) < 7 ? dayName(((new Date(at).getDay() + 6) % 7) + 1) : date.format(at))
  return `${capitalized(day)}, ${timeOfDay(at)}`
}

/** A time of day as typed, `HH:MM`, without the zero before the hour. */
const clockTime = (at: string): string => at.replace(/^0/, '')

export const intervalName = (minutes: number): string =>
  minutes % HOUR === 0 ? t.routinesPage.everyHours(minutes / HOUR) : t.routinesPage.everyMinutes(minutes)

export function describeWhen(when: When): string {
  if (when.kind === 'call') return t.routinesPage.onCall
  if (when.kind === 'every') return intervalName(when.minutes)
  const { days, monthDay } = when
  const time = clockTime(when.at)
  if (monthDay !== undefined) return t.routinesPage.monthly(monthDay, time)
  if (days.length === 7) return t.routinesPage.everyDay(time)
  if (days.join() === '1,2,3,4,5') return t.routinesPage.weekdays(time)
  const [only] = days
  if (days.length === 1 && only !== undefined) return t.routinesPage.oneDay(dayName(only), only > 5, time)
  return t.routinesPage.someDays(capitalized(list(days.map(shortName))), time)
}

/** What the list says at the end of a row. */
export function standing(routine: Routine, now: number): string {
  if (routine.off) return t.routinesPage.offReasons[routine.off]
  const status = routine.runs[0]?.status
  if (status === 'queued' || status === 'running' || status === 'waiting' || status === 'paused') return t.routinesPage.status[status]
  if (!routine.on) return t.routinesPage.off
  return routine.next === undefined ? t.routinesPage.waiting : moment(routine.next, now)
}
