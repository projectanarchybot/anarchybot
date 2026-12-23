import { t } from './texts'

const day = new Intl.DateTimeFormat(t.language, { day: 'numeric', month: 'short' })

const month = new Intl.DateTimeFormat(t.language, { month: 'long' })
const monthAndYear = new Intl.DateTimeFormat(t.language, { month: 'long', year: 'numeric' })
// Canada writes dates the way ISO does.
const isoDay = new Intl.DateTimeFormat('en-CA')
const money = new Intl.NumberFormat(t.language, { style: 'currency', currency: 'USD' })
const roundMoney = new Intl.NumberFormat(t.language, { style: 'currency', currency: 'USD', maximumFractionDigits: 0 })
const oneDecimal = new Intl.NumberFormat(t.language, { maximumFractionDigits: 1 })
const whole = new Intl.NumberFormat(t.language, { maximumFractionDigits: 0 })
const names = new Intl.ListFormat(t.language, { type: 'conjunction' })

/** As a clock is read, "9:05": the formats of the languages pad the hour with a zero. */
export function timeOfDay(at: number): string {
  const moment = new Date(at)
  return `${moment.getHours()}:${String(moment.getMinutes()).padStart(2, '0')}`
}
/** When something happened, as said after "since": a time today, "yesterday", or a date. */
export function since(at: number, now: number): string {
  const days = daysBetween(at, now)
  if (days === 0) return timeOfDay(at)
  return days === 1 ? t.yesterday : day.format(at)
}

/** When something comes, where it stands in a list: only its time today, with its day otherwise. */
export const comingIn = (at: number, now: number): string => (daysBetween(at, now) === 0 ? timeOfDay(at) : comingAt(at, now))

/** When something comes: at a time today, on a date and time otherwise. */
export function comingAt(at: number, now: number): string {
  const time = timeOfDay(at)
  return daysBetween(at, now) === 0 ? t.atTime(time) : t.onDay(`${day.format(at)}, ${time}`)
}

/** The day something happened: "today", "yesterday", or a date. */
export const dayOf = (at: number, now: number): string => (daysBetween(at, now) === 0 ? t.today : since(at, now))

/** `YYYY-MM-DD` here, as the dates of the things are written. */
export const dateOf = (at: number): string => isoDay.format(at)

export const startOfDay = (at: number): number => new Date(at).setHours(0, 0, 0, 0)
export const daysBetween = (at: number, now: number): number => Math.round((startOfDay(now) - startOfDay(at)) / 86_400_000)

export const amountIn = (cents: number, currency: string): string =>
  new Intl.NumberFormat(t.language, { style: 'currency', currency }).format(cents / 100)

export const monthName = (at: number): string => month.format(at)

const weekday = new Intl.DateTimeFormat(t.language, { weekday: 'long' })
/** As people call it: "Quinta", without the "-feira". */
export const weekdayName = (at: number): string => capitalized(weekday.format(at).replace('-feira', ''))

export const capitalized = (words: string): string => words.charAt(0).toLocaleUpperCase(t.language) + words.slice(1)

/** The name of a month, with its year when that is not this one. */
export const monthTitle = (first: Date, now: number): string =>
  capitalized((first.getFullYear() === new Date(now).getFullYear() ? month : monthAndYear).format(first))

export const shortDay = (at: number | Date): string => day.format(at)

const fullDay = new Intl.DateTimeFormat(t.language, { day: 'numeric', month: 'long' })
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
export const list = (items: string[]): string => names.format(items)
export const plain = (value: number): string => whole.format(value)

export function usd(value: number, estimated?: boolean): string {
  const amount = Number.isInteger(value) ? roundMoney.format(value) : money.format(value)
  return estimated ? t.estimated(amount) : amount
}

/** Whole minutes left until then, counting one that has begun. */
export const minutesUntil = (then: number, now: number): number => Math.max(0, Math.ceil((then - now) / 60_000))
/** Whole minutes passed since then, never less than the first. */
export const minutesSince = (then: number, now: number): number => Math.max(1, Math.floor((now - then) / 60_000))

/** A running clock: 0:46, 12:05, 1:02:03. */
export function stopwatch(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000))
  const hours = Math.floor(total / 3600)
  const minutes = Math.floor(total / 60) % 60
  const seconds = String(total % 60).padStart(2, '0')
  return hours > 0 ? `${hours}:${String(minutes).padStart(2, '0')}:${seconds}` : `${minutes}:${seconds}`
}

/** How long something took: 0,8 s, 12 s, 2 min 14 s. */
export function duration(ms: number): string {
  const seconds = ms / 1000
  if (seconds < 10) return `${oneDecimal.format(seconds)} s`
  const total = Math.round(seconds)
  if (total < 60) return `${total} s`
  const rest = total % 60
  return rest === 0 ? `${total / 60} min` : `${Math.floor(total / 60)} min ${rest} s`
}

export function fileSize(bytes: number): string {
  if (bytes < 1000) return `${bytes} B`
  if (bytes < 1_000_000) return `${whole.format(bytes / 1000)} KB`
  return `${oneDecimal.format(bytes / 1_000_000)} MB`
}
