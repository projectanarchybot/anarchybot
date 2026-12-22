import type { App } from '../lib/app.svelte'
import { writtenAt } from '../lib/format'
import { t } from '../lib/page-texts'

/** Who changed something and when, as said after "changed by". */
export const changedBy = (app: App, agentId: string | undefined, at: number, now: number): [who: string, when: string] => [
  agentId === undefined ? t.memoryPage.byYou : app.agent(agentId).name,
  writtenAt(at, now, false).toLocaleLowerCase(t.language),
]
