/** The months of the usage page, each as the first day of it where the person is. */

/** The month `back` months before the one of a time. */
export function monthBack(now: number, back: number): Date {
  const today = new Date(now)
  return new Date(today.getFullYear(), today.getMonth() - back, 1)
}

/** As the server takes it: `2026-12`. */
export const monthKey = (first: Date): string => `${first.getFullYear()}-${String(first.getMonth() + 1).padStart(2, '0')}`

/** How far the clock is ahead of UTC in that month, in minutes. A change of hour inside it is not told apart. */
export const offsetIn = (first: Date): number => -new Date(first.getFullYear(), first.getMonth(), 15).getTimezoneOffset()

/** What the month ends at, keeping the pace of the days so far. The first ones say too little. */
export function forecast(spent: number, today: number, length: number): number | undefined {
  return today > 3 ? Math.round((spent / today) * length) : undefined
}
