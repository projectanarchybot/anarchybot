import type { App } from '../lib/app.svelte'
import { Newest } from '../lib/newest'
import type { Kept, KeptQuestion } from '../lib/protocol'

const newest = new Newest()
let now = $state.raw<Kept>()

/** What the person keeps to be written into pages, as the server last told. */
export const kept = {
  get now() {
    return now
  },
  async change(app: App, question: KeptQuestion): Promise<void> {
    const answer = await newest.answer(app.ask(question), question.type === 'keptForPages')
    if (answer) now = answer
  },
}

/** A site as it is read: the address every one of them has is left out. */
export const shortSite = (site: string): string => site.replace(/^https:\/\//, '')
