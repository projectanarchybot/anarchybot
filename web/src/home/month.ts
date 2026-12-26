import type { Month } from '../lib/protocol'

/** Fewer answers than this in a month say too little to look back at. */
const ENOUGH = 10

export const enough = (month: Month): boolean => month.answers >= ENOUGH

/** The month to look back at, by the clock here: it shows on its last day and on the two after. */
export function monthShown(at: number): { from: number; to: number } | undefined {
  const day = new Date(at)
  const last = new Date(day.getFullYear(), day.getMonth(), day.getDate() + 1).getDate() === 1
  if (!last && day.getDate() > 2) return undefined
  const first = new Date(day.getFullYear(), day.getMonth() - (last ? 0 : 1), 1)
  return { from: first.getTime(), to: new Date(first.getFullYear(), first.getMonth() + 1, 1).getTime() }
}
