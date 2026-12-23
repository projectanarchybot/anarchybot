import type { App } from './app.svelte'
import { writtenAt } from './page-format'
import { t } from './page-texts'

/** Who changed something and when. `you`: how the person is named where it is said. */
export const changedBy = (app: App, agentId: string | undefined, at: number, now: number, you = t.memoryPage.byYou): [who: string, when: string] => [
  agentId === undefined ? you : app.agent(agentId).name,
  writtenAt(at, now, false).toLocaleLowerCase(t.language),
]
