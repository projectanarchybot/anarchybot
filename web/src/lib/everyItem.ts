import type { App } from './app.svelte'
import type { Item, ItemQuestion } from './protocol'

/** How many things the server gives at a time. */
const PAGE = 100

/** Every thing that passes the filter, a page at a time. */
export async function everyItem(app: App, filter: Omit<Extract<ItemQuestion, { type: 'items' }>, 'type' | 'page'>): Promise<Item[]> {
  const found: Item[] = []
  for (let page = 0; ; page++) {
    const more = await app.ask({ type: 'items', ...filter, page })
    found.push(...more)
    if (more.length < PAGE) return found
  }
}
