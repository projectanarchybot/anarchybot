/** The hours a pause may last until, as the clock of this device counts them. */
export type Until = 'hour' | 'tonight' | 'tomorrow' | 'week'

export const UNTIL: readonly Until[] = ['hour', 'tonight', 'tomorrow', 'week']

const at = (now: number, days: number, hour: number): number => {
  const day = new Date(now)
  day.setDate(day.getDate() + days)
  return day.setHours(hour, 0, 0, 0)
}

export function untilAt(until: Until, now: number): number {
  if (until === 'hour') return now + 60 * 60_000
  // Past it, tonight is tomorrow's.
  if (until === 'tonight') return at(now, now < at(now, 0, 18) ? 0 : 1, 18)
  if (until === 'tomorrow') return at(now, 1, 7)
  // The next Monday, never today.
  return at(now, ((8 - new Date(now).getDay()) % 7) || 7, 7)
}
