/** When a window renews or runs out, as told on the screen. */
import { comingAt, daysBetween, timeOfDay } from '../lib/format'
import { shortDay } from '../lib/page-format'
import { t } from '../lib/page-texts'
import type { AccountLimit, LimitWindow } from '../lib/protocol'
import { leftOf } from './limits'

const weekday = new Intl.DateTimeFormat(t.language, { weekday: 'long' })
const shortWeekday = new Intl.DateTimeFormat(t.language, { weekday: 'short' })

/** A day to come, as told in passing: "today", "tomorrow", a day of this week, or a date. */
export function dayAhead(at: number, now: number): string {
  const ahead = -daysBetween(at, now)
  if (ahead <= 0) return t.today
  if (ahead === 1) return t.tomorrow
  // Portuguese drops the ending of the days of the week when speaking.
  return ahead < 7 ? weekday.format(at).replace('-feira', '') : shortDay(at)
}

export function renews({ resetsAt, usedPercent }: LimitWindow, now: number): string {
  if (resetsAt !== undefined) return t.limits.renews(`${dayAhead(resetsAt, now)}, ${timeOfDay(resetsAt)}`)
  // A window that has not started counting says so by having nothing used.
  return usedPercent === 0 ? t.limits.renewsOnUse : t.limits.renewsUnknown
}

/** What to worry about, when there is something. */
export function warningOf(window: LimitWindow, now: number): string | undefined {
  if (leftOf(window) === 0) return t.limits.reached
  return window.runsOutAt === undefined ? undefined : t.limits.runsOut(dayAhead(window.runsOutAt, now))
}

/** The same in the few letters of a line of the list: when it ends before renewing, or renews. */
export function inShort({ resetsAt, usedPercent, runsOutAt }: LimitWindow, now: number): string {
  if (runsOutAt !== undefined) return t.limits.ends(dayAhead(runsOutAt, now))
  if (resetsAt === undefined) return usedPercent === 0 ? t.limits.onUse : ''
  const ahead = -daysBetween(resetsAt, now)
  const day = ahead > 1 && ahead < 7 ? shortWeekday.format(resetsAt) : dayAhead(resetsAt, now)
  return `${day.charAt(0).toUpperCase()}${day.slice(1)}, ${timeOfDay(resetsAt)}`
}

/** When one that rests comes back: the hour alone on the day itself. */
export const backAt = (at: number, now: number): string =>
  daysBetween(at, now) === 0 ? timeOfDay(at) : `${dayAhead(at, now)}, ${timeOfDay(at)}`

/** Said when the last question was not answered: what is shown was seen before it. */
export function staleNote({ stale, windows }: AccountLimit, now: number): string | undefined {
  if (!stale) return
  const seenAt = Math.max(0, ...windows.map((one) => one.seenAt))
  return seenAt === 0 ? t.limits.noAnswer : t.limits.noAnswerSince(comingAt(seenAt, now))
}
