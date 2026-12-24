/** What the page of how the bots did says of the numbers the server counted. */
import { usd } from '../lib/format'
import { dateOf } from '../lib/page-format'
import { t } from '../lib/page-texts'
import type { BotPerformance, Performance } from '../lib/protocol'

export type Period = 'week' | 'month'

const sum = (bots: BotPerformance[], of: (bot: BotPerformance) => number): number => bots.reduce((all, bot) => all + of(bot), 0)

/** Late in a third or more of those with a day. */
export const isLate = (bot: Pick<BotPerformance, 'withDay' | 'inTime'>): boolean => bot.withDay > 0 && (bot.withDay - bot.inTime) * 3 >= bot.withDay

/** The part delivered by its day, in hundredths; unknown where nothing had a day. */
export const percent = (inTime: number, withDay: number): number | undefined => (withDay > 0 ? Math.round((inTime / withDay) * 100) : undefined)

export function totals({ bots, before }: Performance) {
  const delivered = sum(bots, (bot) => bot.delivered)
  const withDay = sum(bots, (bot) => bot.withDay)
  const inTime = sum(bots, (bot) => bot.inTime)
  const redone = sum(bots, (bot) => bot.redone)
  const known = bots.every((bot) => bot.costUsd !== undefined)
  return {
    delivered,
    difference: delivered - before,
    share: percent(inTime, withDay),
    late: withDay - inTime,
    redone,
    /** Who more than half of what was sent back came from. */
    mostFrom: bots.find((bot) => bot.redone * 2 > redone),
    cost: known ? sum(bots, (bot) => bot.costUsd ?? 0) : undefined,
    estimated: bots.some((bot) => bot.estimated),
  }
}

/** What one delivery cost, said in cents while it is less than a dollar. */
export const priceEach = (cost: number, delivered: number): string => {
  const each = cost / delivered
  return each < 1 ? t.performance.cents(Math.round(each * 100)) : usd(each)
}

const weekday = new Intl.DateTimeFormat(t.language, { weekday: 'short' })

/** The bars of the deliveries: a day each in a week, and a week each, told by its first day, in a month. */
export function bars({ days, today, from }: Performance, period: Period): { label: string; count: number; now: boolean }[] {
  const size = period === 'week' ? 1 : 7
  const at = (day: number): Date => {
    const date = new Date(from)
    date.setDate(date.getDate() + day)
    return date
  }
  const name = (day: number): string => {
    if (period === 'month') return String(Number(dateOf(at(day).getTime()).slice(8)))
    const short = weekday.format(at(day)).replace('.', '')
    return short.charAt(0).toLocaleUpperCase(t.language) + short.slice(1)
  }
  return Array.from({ length: Math.ceil(days.length / size) }, (_, index) => {
    const first = index * size
    return {
      label: name(first),
      count: days.slice(first, first + size).reduce((all, one) => all + one, 0),
      now: today >= first && today < first + size,
    }
  })
}
