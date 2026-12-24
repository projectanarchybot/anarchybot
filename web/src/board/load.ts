import type { App } from '../lib/app.svelte'
import { everyItem } from '../lib/everyItem'
import type { Item } from '../lib/protocol'
import { STAGES, startOfWeek } from './board'

export type Board = {
  cards: Item[]
  /** The parts of the tasks, which are no cards of their own. */
  parts: Item[]
}

/** Every card of the board: those of the stages that wait for something, and what was done this week. */
export async function loadBoard(app: App, now: number): Promise<Board> {
  const stages = STAGES.map((stage) => everyItem(app, { stage, ...(stage === 'done' && { doneSince: startOfWeek(now) }) }))
  const [cards, parts] = await Promise.all([Promise.all(stages), everyItem(app, { parts: true })])
  return { cards: cards.flat(), parts }
}
