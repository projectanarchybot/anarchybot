import { t } from '../lib/page-texts'
import type { Cell, Column } from '../lib/protocol'
import { readNumber, typedNumber } from '../things/money'

const number = new Intl.NumberFormat(t.language)
const date = new Intl.DateTimeFormat(t.language, { timeZone: 'UTC' })

/** A value as the person reads it: money comes in cents and a date as `YYYY-MM-DD`. */
export function shownCell(column: Column, value: Cell): string {
  if (value === null) return ''
  if (column.kind === 'yesno') return value ? t.tables.yes : t.tables.no
  if (column.kind === 'date') return date.format(Date.parse(String(value)))
  if (typeof value !== 'number') return String(value)
  if (column.kind === 'money') return new Intl.NumberFormat(t.language, { style: 'currency', currency: column.currency }).format(value / 100)
  return number.format(value)
}

/** A value as it is written in the field that changes it, which `typedCell` reads back. */
export function writtenCell(column: Column, value: Cell): string {
  if (value === null) return ''
  if (column.kind === 'yesno') return value ? 'yes' : 'no'
  if (column.kind === 'money') return String(Number(value) / 100)
  return column.kind === 'number' && typeof value === 'number' ? typedNumber(value) : String(value)
}

/** What was written in that field, a number already read in the language it was written in. */
export const typedCell = (column: Column, written: string): Cell =>
  column.kind === 'number' ? (readNumber(written, t.language) ?? written) : written
