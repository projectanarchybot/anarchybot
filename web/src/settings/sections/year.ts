/** What the profile makes of the requests of each day of a year. */

/** The day of the week of each day, Sunday first, and how many requests fell on each weekday. */
export function byWeekday(year: number, days: number[]): number[] {
  const first = new Date(Date.UTC(year, 0, 1)).getUTCDay()
  const sums = new Array<number>(7).fill(0)
  days.forEach((requests, day) => (sums[(first + day) % 7]! += requests))
  return sums
}

/** One path for each intensity, and not one element for each of more than 365 days: none, little, some, much. */
export function squares(year: number, days: number[]): { width: number; paths: string[] } {
  const first = new Date(Date.UTC(year, 0, 1)).getUTCDay()
  const most = Math.max(1, ...days)
  const paths = ['', '', '', '']
  days.forEach((requests, day) => {
    const level = requests === 0 ? 0 : Math.ceil((requests / most) * 3)
    const x = Math.floor((first + day) / 7) * STEP
    const y = ((first + day) % 7) * STEP
    paths[level] = `${paths[level]}M${x} ${y + 2}q0-2 2-2h6q2 0 2 2v6q0 2-2 2h-6q-2 0-2-2z`
  })
  return { width: Math.ceil((first + days.length) / 7) * STEP - GAP, paths }
}

/** The part of that drawing with the weeks that end in the one of `today`, for a narrow screen. */
export function lastWeeks(year: number, today: number, weeks: number): { x: number; width: number } {
  const first = new Date(Date.UTC(year, 0, 1)).getUTCDay()
  const start = Math.max(0, Math.floor((first + today) / 7) - weeks + 1)
  return { x: start * STEP, width: weeks * STEP - GAP }
}

const SIDE = 10
const GAP = 3
const STEP = SIDE + GAP
export const HEIGHT = 7 * STEP - GAP

/** Which day of the year it is where this browser is, from zero. */
export const dayOfYear = (at: number): number => {
  const day = new Date(at)
  return (Date.UTC(day.getFullYear(), day.getMonth(), day.getDate()) - Date.UTC(day.getFullYear(), 0, 1)) / 86_400_000
}

/** The share of each bot: of what it cost, or of the requests where no cost is known. */
export function shares<T extends { requests: number; spentUsd: number }>(bots: T[]): (T & { share: number })[] {
  const spent = bots.reduce((sum, bot) => sum + bot.spentUsd, 0)
  const asked = bots.reduce((sum, bot) => sum + bot.requests, 0)
  const of = (bot: T) => (spent > 0 ? bot.spentUsd / spent : bot.requests / asked)
  return bots.map((bot) => ({ ...bot, share: Math.round(of(bot) * 100) })).sort((one, other) => other.share - one.share)
}
