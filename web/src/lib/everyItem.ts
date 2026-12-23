import type { App } from './app.svelte'
import type { Fact, Item, ItemQuestion } from './protocol'

/** How many things, or sentences, the server gives at a time. */
const PAGE = 100

async function everyPage<T>(ask: (page: number) => Promise<T[]>): Promise<T[]> {
  const found: T[] = []
  for (let page = 0; ; page++) {
    const more = await ask(page)
    found.push(...more)
    if (more.length < PAGE) return found
  }
}

/** Every thing that passes the filter, a page at a time. */
export const everyItem = (app: App, filter: Omit<Extract<ItemQuestion, { type: 'items' }>, 'type' | 'page'>): Promise<Item[]> =>
  everyPage((page) => app.ask({ type: 'items', ...filter, page }))

/** Every sentence known of the person, or every one of the archive. */
export const everyFact = (app: App, archived: boolean): Promise<Fact[]> => everyPage((page) => app.ask({ type: 'facts', archived, page }))
