import type { App } from '../lib/app.svelte'
import { everyItem } from '../lib/everyItem'
import type { Item } from '../lib/protocol'
import { STAGES, startOfWeek } from './board'

/** Every card of the board: those of the stages that wait for something, and what was done this week. */
export async function loadBoard(app: App, now: number): Promise<Item[]> {
  const stages = STAGES.map((stage) => everyItem(app, { stage, ...(stage === 'done' && { doneSince: startOfWeek(now) }) }))
  return (await Promise.all(stages)).flat()
}
