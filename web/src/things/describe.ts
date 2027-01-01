/** What one row says of a thing, whatever its kind: one function, so that there is one row. */
import { monthName, startOfDay } from '../lib/format'
import { amountIn, shortDay } from '../lib/page-format'
import { t } from '../lib/page-texts'
import type { Item } from '../lib/protocol'
import { READY_LIST } from '../lib/route'
import { more } from '../ui/moreIcons'
import { addDays, dayLabel, dayStart, daysUntil, today } from './dates'
import { isKind, lookOf, type Tone } from './kinds'

type Lead = null | { check: boolean } | { letter: string; tone: Tone } | { icon: ReturnType<typeof lookOf>['icon']; tone: Tone; mark?: string }

export type RowView = {
  lead: Lead
  title: string
  sub?: string
  /** A word at the end of the line. */
  end?: string
  tag?: { text: string; tone: 'blue' | 'green' }
  /** A habit: how many times of those of the week. */
  week?: { done: number; of: number }
}

export type Money = { cents: number; currency: string }

export const moneyOf = (item: Item): Money | undefined => item.data.amount as Money | undefined
export const written = (money: Money): string => amountIn(money.cents, money.currency)
export const textOf = (item: Item, name: string): string => (typeof item.data[name] === 'string' ? (item.data[name] as string) : '')

const LETTER_TONES: Tone[] = ['green', 'blue', 'pink', 'violet', 'orange']

/** The days of this week, from Monday, on which a habit was done. */
function doneThisWeek(item: Item, now: number): number {
  const today = new Date(now)
  const monday = addDays(startOfDay(now), -((today.getDay() + 6) % 7))
  const marks = (item.data.marks as string[] | undefined) ?? []
  return marks.filter((mark) => dayStart(mark) >= monday).length
}

function birthdayIn(birthday: string, now: number): number {
  const born = new Date(dayStart(birthday))
  const next = new Date(now)
  next.setMonth(born.getMonth(), born.getDate())
  next.setHours(0, 0, 0, 0)
  if (next.getTime() < startOfDay(now)) next.setFullYear(next.getFullYear() + 1)
  return Math.round((next.getTime() - startOfDay(now)) / 86_400_000)
}

const sentences = (parts: (string | undefined)[]): string | undefined => parts.filter(Boolean).join('. ') || undefined

function contact(item: Item, now: number): RowView {
  const birthday = textOf(item, 'birthday')
  const soon = birthday ? birthdayIn(birthday, now) : undefined
  const tone = LETTER_TONES[(item.title.codePointAt(0) ?? 0) % LETTER_TONES.length]!
  const talked = textOf(item, 'last_talked')
  // A birthday that is near says more than the last time they talked.
  const next = soon !== undefined && soon <= 30 ? t.things.birthdayIn(soon) : talked ? t.things.talked(Math.max(0, -daysUntil(talked, now))) : undefined
  return {
    lead: { letter: item.title.slice(0, 1).toUpperCase(), tone },
    title: item.title,
    sub: sentences([textOf(item, 'how_known'), next]),
  }
}

function parcel(item: Item, now: number): RowView {
  const arrived = item.doneAt !== undefined
  const when = item.day ? (arrived ? t.things.delivered(dayLabel(item.day, now)) : t.things.arrives(dayLabel(item.day, now))) : undefined
  return {
    lead: { icon: arrived ? more.packageCheck : lookOf('parcel').icon, tone: arrived ? 'green' : 'yellow' },
    title: item.title,
    sub: sentences([when, textOf(item, 'last_state'), textOf(item, 'from') === 'notice' ? t.things.fromNotice : undefined]),
    tag: arrived ? { text: t.things.arrived, tone: 'green' } : { text: t.things.onTheWay, tone: 'blue' },
  }
}

function upkeep(item: Item, now: number): RowView {
  const km = item.data.km as number | undefined
  const when = item.day ? t.things.on(dayLabel(item.day, now)) : undefined
  const lead: Lead = textOf(item, 'of') === 'car' ? { icon: more.car, tone: 'orange' } : lookOf('upkeep')
  const shown = item.data.km_now as number | undefined
  // How far is left, once the person said what the car shows; otherwise, at how far it is due.
  const distance = km === undefined ? undefined : shown !== undefined && shown < km ? t.things.kmLeft(km - shown) : t.things.atKm(km)
  return { lead, title: item.title, sub: sentences([distance, when]) }
}

export const doneToday = (item: Item): boolean => ((item.data.marks as string[] | undefined) ?? []).includes(today())

const habit = (item: Item, now: number): RowView => ({
  lead: null,
  title: item.title,
  week: { done: doneThisWeek(item, now), of: (item.data.per_week as number | undefined) ?? 1 },
})

function bookmark(item: Item): RowView {
  return { lead: lookOf('bookmark'), title: item.title, sub: textOf(item, 'summary') || textOf(item, 'address') }
}

/** What has an amount and a day: an expense, a bill or a subscription, seen among all things. */
function paid(item: Item, now: number): RowView {
  const money = moneyOf(item)
  const used = textOf(item, 'used')
  return {
    lead: lookOf(item.kind),
    title: item.title,
    sub: used ? t.things.unusedSince(monthName(dayStart(used))) : item.day ? dayLabel(item.day, now) : undefined,
    end: money && written(money),
  }
}

function entry(item: Item, mine: (by: string) => boolean, doneBy?: { by: string; when: string }): RowView {
  const done = item.doneAt !== undefined
  const added = mine(item.madeBy) ? item.text : t.things.added(item.madeBy) + (item.text ? `, ${item.text}` : '')
  return {
    lead: { check: done },
    title: item.title,
    sub: done ? (doneBy && !mine(doneBy.by) ? `${doneBy.by}, ${doneBy.when.toLowerCase()}` : undefined) : added || undefined,
    end: textOf(item, 'quantity') || undefined,
  }
}

export function describe(item: Item, now: number, mine: (by: string) => boolean, doneBy?: { by: string; when: string }): RowView {
  switch (item.kind) {
    case 'entry':
      return entry(item, mine, doneBy)
    case 'contact':
      return contact(item, now)
    case 'parcel':
      return parcel(item, now)
    case 'upkeep':
      return upkeep(item, now)
    case 'habit':
      return habit(item, now)
    case 'bookmark':
      return bookmark(item)
    case 'meal':
      return { lead: { icon: more.utensils, tone: 'pink' }, title: item.title, sub: item.day ? dayLabel(item.day, now) : undefined }
    case 'expense':
    case 'bill':
    case 'subscription':
      return paid(item, now)
    default:
      return {
        lead: lookOf(item.kind),
        title: item.title,
        sub: item.day ? dayLabel(item.day, now) : isKind(item.kind) ? undefined : t.things.task,
      }
  }
}

/** The address of the list a thing is in. */
export const listOf = (item: Item): string => (item.kind === 'entry' ? item.list : READY_LIST + item.kind)

export const dueLabel = (day: string, now: number): { text: string; late: boolean } => {
  const days = daysUntil(day, now)
  if (days === 0) return { text: t.things.dueToday, late: true }
  if (days < 0) return { text: t.things.overdue(shortDay(dayStart(day))), late: true }
  return { text: dayLabel(day, now), late: false }
}
