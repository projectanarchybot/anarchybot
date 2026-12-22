import { startOfDay } from './format'

/** How many days the screen looks back. */
export const DAYS_SHOWN = 14

/** For each of the last days, oldest first, whether there is a copy of it. */
export function daysWithCopy(copies: number[], now: number): boolean[] {
  const days = new Set(copies.map(startOfDay))
  const day = new Date(startOfDay(now))
  return Array.from({ length: DAYS_SHOWN }, () => {
    const had = days.has(day.getTime())
    day.setDate(day.getDate() - 1)
    return had
  }).reverse()
}

/** Days in a row with a copy, ending today, or yesterday while today's is still to come. */
export function streak(days: boolean[]): number {
  const upTo = days.at(-1) ? days : days.slice(0, -1)
  return upTo.length - 1 - upTo.lastIndexOf(false)
}
