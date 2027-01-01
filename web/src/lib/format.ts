import { t } from './texts'

export const day = new Intl.DateTimeFormat(t.language, { day: 'numeric', month: 'short' })

export const month = new Intl.DateTimeFormat(t.language, { month: 'long' })
const money = new Intl.NumberFormat(t.language, { style: 'currency', currency: 'USD' })
const roundMoney = new Intl.NumberFormat(t.language, { style: 'currency', currency: 'USD', maximumFractionDigits: 0 })
const fine = new Intl.NumberFormat(t.language, { style: 'currency', currency: 'USD', maximumFractionDigits: 3 })
export const oneDecimal = new Intl.NumberFormat(t.language, { maximumFractionDigits: 1 })
export const whole = new Intl.NumberFormat(t.language, { maximumFractionDigits: 0 })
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

/** When something comes: at a time today, on a date and time otherwise. */
export function comingAt(at: number, now: number): string {
  const time = timeOfDay(at)
  return daysBetween(at, now) === 0 ? t.atTime(time) : t.onDay(`${day.format(at)}, ${time}`)
}

export const startOfDay = (at: number): number => new Date(at).setHours(0, 0, 0, 0)
export const daysBetween = (at: number, now: number): number => Math.round((startOfDay(now) - startOfDay(at)) / 86_400_000)

export const monthName = (at: number): string => month.format(at)

export const list = (items: string[]): string => names.format(items)
/** What is left in an account, in the money the service says it in. */
export const moneyOf = (value: number, currency: string): string => new Intl.NumberFormat(t.language, { style: 'currency', currency }).format(value)
/** A price of a million words, which may be a fraction of a cent. */
export const price = (value: number): string => fine.format(value)

export const plain = (value: number): string => whole.format(value)

export function usd(value: number, estimated?: boolean): string {
  const amount = Number.isInteger(value) ? roundMoney.format(value) : money.format(value)
  return estimated ? t.estimated(amount) : amount
}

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
