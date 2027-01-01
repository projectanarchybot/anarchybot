// The ways of writing dates and amounts that only what opens later uses, so that the first screen
// does not download them.
import { comingAt, day, daysBetween, duration, month, oneDecimal, since, timeOfDay, whole } from './format'
import type { Price } from './protocol'
import { t } from './texts'

const monthAndYear = new Intl.DateTimeFormat(t.language, { month: 'long', year: 'numeric' })
// Canada writes dates the way ISO does.
const isoDay = new Intl.DateTimeFormat('en-CA')

/** When something comes, where it stands in a list: only its time today, with its day otherwise. */
export const comingIn = (at: number, now: number): string => (daysBetween(at, now) === 0 ? timeOfDay(at) : comingAt(at, now))

/** The day something happened: "today", "yesterday", or a date. */
export const dayOf = (at: number, now: number): string => (daysBetween(at, now) === 0 ? t.today : since(at, now))

/** The same at the start of a line: "Today, 9:12". */
export const seenAt = (at: number, now: number): string => `${dayOf(at, now)}, ${timeOfDay(at)}`

/** The day and the hour something happened: "today, 9:12". */
export const dayAndTime = (at: number, now: number): string => `${dayOf(at, now).toLowerCase()}, ${timeOfDay(at)}`

/** `YYYY-MM-DD` here, as the dates of the things are written. */
export const dateOf = (at: number): string => isoDay.format(at)

export const amountIn = (cents: number, currency: string): string =>
  new Intl.NumberFormat(t.language, { style: 'currency', currency }).format(cents / 100)

/** As a price is said: without cents when it has none. */
export const priceOf = ({ cents, currency }: Price): string =>
  new Intl.NumberFormat(t.language, { style: 'currency', currency, ...(cents % 100 === 0 && { minimumFractionDigits: 0, maximumFractionDigits: 0 }) }).format(
    cents / 100,
  )

const weekday = new Intl.DateTimeFormat(t.language, { weekday: 'long' })
/** As people call it: "Quinta", without the "-feira". */
export const weekdayName = (at: number): string => capitalized(weekday.format(at).replace('-feira', ''))

export const capitalized = (words: string): string => words.charAt(0).toLocaleUpperCase(t.language) + words.slice(1)

/** A month as said within a sentence, with its year when that is not this one. */
export const monthSaid = (at: number, now: number): string =>
  (new Date(at).getFullYear() === new Date(now).getFullYear() ? month : monthAndYear).format(at)

/** The name of a month, as a title. */
export const monthTitle = (first: Date, now: number): string => capitalized(monthSaid(first.getTime(), now))

export const shortDay = (at: number | Date): string => day.format(at)

const fullDay = new Intl.DateTimeFormat(t.language, { day: 'numeric', month: 'long' })
const inFigures = new Intl.DateTimeFormat(t.language, { day: '2-digit', month: '2-digit', year: 'numeric' })
/** A day that may be of another year, in figures for where room is short: the end of a certificate. */
export const numericDate = (at: number): string => inFigures.format(at)

/** A day with the whole name of its month, "5 de janeiro". */
export const longDay = (at: number): string => fullDay.format(at)

/** When a message was written, as told in a list of them. `brief` where room is short. */
export function writtenAt(at: number, now: number, brief: boolean): string {
  const days = daysBetween(at, now)
  if (days > 1) return day.format(at)
  const name = capitalized(days === 0 ? t.today : t.yesterday)
  if (brief) return days === 0 ? timeOfDay(at) : name
  return `${name}, ${timeOfDay(at)}`
}

/** The time spent on many answers: 40 s, 52 min, 3 h 12. */
export function workTime(ms: number): string {
  const minutes = Math.round(ms / 60_000)
  if (ms < 60_000) return duration(ms)
  if (minutes < 60) return `${minutes} min`
  const rest = minutes % 60
  return rest === 0 ? `${minutes / 60} h` : `${Math.floor(minutes / 60)} h ${String(rest).padStart(2, '0')}`
}

/** Whole minutes left until then, counting one that has begun. */
export const minutesUntil = (then: number, now: number): number => Math.max(0, Math.ceil((then - now) / 60_000))
/** Whole minutes passed since then, never less than the first. */
export const minutesSince = (then: number, now: number): number => Math.max(1, Math.floor((now - then) / 60_000))

export function fileSize(bytes: number): string {
  if (bytes < 1000) return `${bytes} B`
  if (bytes < 1_000_000) return `${whole.format(bytes / 1000)} KB`
  if (bytes < 1_000_000_000) return `${oneDecimal.format(bytes / 1_000_000)} MB`
  return `${oneDecimal.format(bytes / 1_000_000_000)} GB`
}
