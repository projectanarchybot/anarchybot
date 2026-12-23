import type { App } from '../lib/app.svelte'
import type { Item } from '../lib/protocol'
import { STAGES, startOfWeek } from './board'

/** How many things the server gives at a time. */
const PAGE = 100

/** Every card of the board: those of the stages that wait for something, and what was done this week. */
export async function loadBoard(app: App, now: number): Promise<Item[]> {
  const stages = STAGES.map(async (stage) => {
    const found: Item[] = []
    for (let page = 0; ; page++) {
      const more = await app.ask({ type: 'items', stage, ...(stage === 'done' && { doneSince: startOfWeek(now) }), page })
      found.push(...more)
      if (more.length < PAGE) return found
    }
  })
  return (await Promise.all(stages)).flat()
}
