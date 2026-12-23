/** How days and hours are said on the calendar. */
import { timeOfDay } from '../lib/format'
import { t } from '../lib/page-texts'
import type { Entry } from './week'

const format = (options: Intl.DateTimeFormatOptions) => {
  let made: Intl.DateTimeFormat | undefined
  return (at: number | Date) => (made ??= new Intl.DateTimeFormat(t.language, options)).format(at)
}

const short = format({ weekday: 'short' })
const narrowDay = format({ weekday: 'narrow' })
const long = format({ day: 'numeric', month: 'long' })
const named = format({ weekday: 'long', day: 'numeric' })

/** "Seg", without the dot some languages put. */
export const shortWeekday = (at: number): string => {
  const said = short(at).replace('.', '')
  return said.charAt(0).toLocaleUpperCase(t.language) + said.slice(1)
}

export const narrowWeekday = (at: number): string => narrowDay(at).toLocaleUpperCase(t.language)

/** "Terça-feira, 22", as a screen reader hears a day. */
export const dayTitle = (at: number): string => named(at)

export const weekTitle = (first: number, last: number): string => t.agendaPage.range(new Date(first), new Date(last), long)

/** "14:00 às 15:00", or that it takes the whole day. */
export const hoursOf = ({ allDay, startAt, endAt }: Entry): string =>
  allDay ? t.agendaPage.allDay : t.agendaPage.between(timeOfDay(startAt), timeOfDay(endAt))
