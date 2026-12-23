/** Days as the things keep them, `YYYY-MM-DD`, and as a person reads them. */
import { since, startOfDay } from '../lib/format'
import { dateOf, longDay, weekdayName } from '../lib/page-format'
import { t } from '../lib/page-texts'

export const dayStart = (day: string): number => new Date(`${day}T00:00:00`).getTime()

export function addDays(at: number, days: number): number {
  const moved = new Date(at)
  moved.setDate(moved.getDate() + days)
  return moved.getTime()
}

/** Whole days from today to a day: negative when it went by. */
export const daysUntil = (day: string, now: number): number => Math.round((dayStart(day) - startOfDay(now)) / 86_400_000)

/** "Hoje", "Sexta, 25" within the week to come, "Domingo" within the one gone, "5 de janeiro" further. */
export function dayLabel(day: string, now: number): string {
  const days = daysUntil(day, now)
  if (days === 0) return t.things.today
  if (days === 1) return t.things.tomorrow
  const at = dayStart(day)
  if (days === -1) return t.things.yesterday
  if (days > 1 && days < 7) return `${weekdayName(at)}, ${new Date(at).getDate()}`
  return days < 0 && days > -7 ? weekdayName(at) : longDay(at)
}

/** When something was written down or happened, in a list of the latest. */
export function ago(at: number, now: number): string {
  if (now - at < 60_000) return t.things.now
  const said = since(at, now)
  return said.charAt(0).toUpperCase() + said.slice(1)
}

export const today = (): string => dateOf(Date.now())

/** "07:30" as a clock is read, "7:30". */
export const clockTime = (time: string): string => time.replace(/^0/, '')
