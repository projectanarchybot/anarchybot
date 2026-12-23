/** What the page of health counts from the things: the doses of today and a measure over a week. */
import { dateOf } from '../lib/page-format'
import type { Item } from '../lib/protocol'
import { addDays } from './dates'

type Dose = { time: string; taken: boolean }

/** The doses of a medicine that today has. */
export function dosesOf(medicine: Item, today: string): Dose[] {
  const until = medicine.data.until as string | undefined
  if (until !== undefined && until < today) return []
  const marks = (medicine.data.marks as string[] | undefined) ?? []
  const times = (medicine.data.times as string[] | undefined) ?? []
  return times.map((time) => ({ time, taken: marks.includes(`${today} ${time}`) }))
}

export type Day = { day: string; at: number; reading?: Item }

export type Week = {
  /** What is measured. */
  measure: string
  days: Day[]
  lowest: number
  highest: number
  last: Item
}

export const valueOf = (item: Item): number => item.data.value as number

/** The readings of one measure over the last seven days, the latest of each day; none without one. */
export function weekOf(health: Item[], now: number): Week | undefined {
  const measured = health
    .filter((one) => typeof one.data.value === 'number' && typeof one.data.measure === 'string' && one.day !== undefined)
    .toSorted((a, b) => a.day!.localeCompare(b.day!) || a.createdAt - b.createdAt)
  const last = measured.at(-1)
  if (!last) return undefined
  const measure = last.data.measure as string
  const days = Array.from({ length: 7 }, (_, at): Day => {
    const moment = addDays(now, at - 6)
    const day = dateOf(moment)
    return { day, at: moment, reading: measured.findLast((one) => one.day === day && one.data.measure === measure) }
  })
  const values = days.flatMap((one) => (one.reading ? [valueOf(one.reading)] : []))
  if (values.length === 0) return undefined
  return { measure, days, lowest: Math.min(...values), highest: Math.max(...values), last }
}

/** How high a day is drawn, in pixels, between the lowest and the highest of the week. */
export const heightOf = (reading: Item, week: Week): number =>
  20 + ((valueOf(reading) - week.lowest) / (week.highest - week.lowest || 1)) * 60
