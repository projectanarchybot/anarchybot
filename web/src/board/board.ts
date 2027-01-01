/** What the board decides without the screen: where a card may go, and what it says of its time. */
import { daysBetween, timeOfDay } from '../lib/format'
import { dateOf, shortDay, weekdayName } from '../lib/page-format'
import type { Agent, Item, Priority, Stage, TaskPerson } from '../lib/protocol'
import { t } from '../lib/page-texts'

/** The element that says how the keyboard moves a card, which every card points to. */
export const KEYS_HINT = 'board-keys'

export const STAGES: readonly Stage[] = ['todo', 'doing', 'waiting', 'done']

/** The name of one on a task: a bot's as it is now, and the owner who wrote none is still named. */
export const onTaskName = (one: Pick<TaskPerson, 'who' | 'name' | 'bot'>, bot: Agent | undefined): string => (one.bot ? (bot?.name ?? one.name) : one.name || t.owner)

/**
 * Whether the task is theirs to change. One of somebody else is only listed to who was added to
 * it, who hands in their part and nothing more: the server refuses the rest.
 */
export const mayChange = (item: Pick<Item, 'owner'>, person: string): boolean => item.owner === undefined || item.owner === person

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

const URGENCY: Record<Priority, number> = { urgent: 2, normal: 1, low: 0 }

/** The urgent first and what has no hurry last, each as they were placed. */
export const byUrgency = <T extends Pick<Item, 'priority'>>(column: T[]): T[] =>
  [...column].sort((one, other) => URGENCY[other.priority ?? 'normal'] - URGENCY[one.priority ?? 'normal'])

/** What a part says of itself under its name. `working` is its running time, when there is one. */
export function partState(part: Item, parts: Item[], working?: string): string {
  const stage = part.stage ?? 'todo'
  if (stage === 'done') return part.text || t.board.columns.done
  if (stage === 'doing') return working === undefined ? t.board.columns.doing : t.board.working(working)
  if (stage === 'waiting') return t.board.columns.waiting
  if (part.reason === 'nobody') return t.board.nobodyFree
  if (part.reason !== undefined) return part.reason === 'stopped' ? t.board.stopped : t.board.failed
  const waited = parts.find((one) => one.id === part.waitsFor)
  return waited && waited.stage !== 'done' ? t.board.after(waited.title) : t.board.columns.todo
}

/** The parts of each task, those a bot only suggested apart. */
export function partsByTask(parts: Item[]): Map<string, { taken: Item[]; suggested: Item[] }> {
  const tasks = new Map<string, { taken: Item[]; suggested: Item[] }>()
  for (const part of parts) {
    const task = tasks.get(part.parent!) ?? { taken: [], suggested: [] }
    ;(part.proposed ? task.suggested : task.taken).push(part)
    tasks.set(part.parent!, task)
  }
  return tasks
}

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
