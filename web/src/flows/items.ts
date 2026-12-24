/** A list read from a file with columns, here in the browser: only what it holds is sent. */
import { csvRows } from '../lib/csv'
import type { ItemSource } from '../lib/protocol'

/** The most items a list is done for. */
export const MOST_ITEMS = 200

export type FileSource = Extract<ItemSource, { of: 'rows' }>

/** The named columns of a file and the rows under them; nothing where it has none. Spreadsheets of
 * some languages split by semicolons, and tabs split a `.tsv`. */
export function fileSource(name: string, text: string): FileSource | undefined {
  const plain = text.replace(/^\uFEFF/, '')
  const [head = ''] = plain.split('\n', 1)
  const separator = head.includes('\t') ? '\t' : head.split(';').length > head.split(',').length ? ';' : ','
  const [columns, ...rows] = csvRows(plain, separator)
  const filled = rows.filter((row) => row.some((cell) => cell.trim() !== ''))
  if (!columns || columns.every((column) => column.trim() === '') || filled.length === 0) return undefined
  return { of: 'rows', name: name.replace(/\.[^.]*$/, ''), columns, rows: filled }
}
