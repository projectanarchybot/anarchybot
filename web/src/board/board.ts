/** What the board decides without the screen: where a card may go, and what it says of its time. */
import { daysBetween, timeOfDay } from '../lib/format'
import { dateOf, shortDay, weekdayName } from '../lib/page-format'
import type { Item, Stage } from '../lib/protocol'
import { t } from '../lib/page-texts'

/** The element that says how the keyboard moves a card, which every card points to. */
export const KEYS_HINT = 'board-keys'

export const STAGES: readonly Stage[] = ['todo', 'doing', 'waiting', 'done']

/** A bot is on it: taking it out of there stops the bot. */
export const withBot = (item: Pick<Item, 'stage'>): boolean => item.stage === 'doing' || item.stage === 'waiting'

export type Move = { kind: 'move'; stage: Stage; before?: string } | { kind: 'start' } | { kind: 'repeats' } | { kind: 'none' }

/** What letting a card go in a column, above `before` or at its end, asks of the server. */
export function planMove(item: Pick<Item, 'id' | 'stage' | 'repeat'>, stage: Stage, before?: string): Move {
  if (stage === item.stage) return before === item.id ? { kind: 'none' } : { kind: 'move', stage, before }
  // Only the bot puts a card in wait, and one that is on a card stays on it.
  if (stage === 'waiting' || (stage === 'doing' && withBot(item))) return { kind: 'none' }
  if (stage !== 'doing') return { kind: 'move', stage, before }
  return item.repeat ? { kind: 'repeats' } : { kind: 'start' }
}

/** The columns the arrows go through. A card that waits is where the doing ones are. */
const WAY: readonly Stage[] = ['todo', 'doing', 'done']

/** The column beside that of a card, `by` places along. */
export const beside = (item: Pick<Item, 'stage'>, by: -1 | 1): Stage | undefined =>
  WAY[WAY.indexOf(item.stage === 'waiting' ? 'doing' : (item.stage ?? 'todo')) + by]

/** The card to go above, to move one place up or down in its column. */
export function reorder(column: Pick<Item, 'id'>[], id: string, by: -1 | 1): { before?: string } | undefined {
  const at = column.findIndex((one) => one.id === id)
  const other = at + by
  if (at < 0 || other < 0 || other >= column.length) return undefined
  return { before: column[by < 0 ? other : other + 1]?.id }
}

const capitalized = (words: string): string => words.charAt(0).toLocaleUpperCase(t.language) + words.slice(1)

/** The day a task is for: "Hoje", "Quinta", or a date. `day` is `YYYY-MM-DD`. */
export function dayFor(day: string, now: number): string {
  const at = new Date(`${day}T12:00`).getTime()
  const ahead = -daysBetween(at, now)
  if (day === dateOf(now)) return capitalized(t.today)
  if (ahead === 1) return capitalized(t.tomorrow)
  return ahead > 1 && ahead < 7 ? weekdayName(at) : shortDay(at)
}

/** When it was finished, in this week: the hour today, the day before. */
export const finishedAt = (at: number, now: number): string => (daysBetween(at, now) === 0 ? timeOfDay(at) : weekdayName(at))

/** The start of the week, a Monday. */
export function startOfWeek(now: number): number {
  const day = new Date(now)
  day.setHours(0, 0, 0, 0)
  day.setDate(day.getDate() - ((day.getDay() + 6) % 7))
  return day.getTime()
}
