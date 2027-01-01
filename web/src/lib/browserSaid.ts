import { t } from './page-texts'
import type { Workspace } from './protocol'

/** `missing`: the bots have none until something changes. `button`: what asking for it again is called. */
export type BrowserSaid = { text: string; missing: boolean; button?: string }

/** How the browser of the bots stands, in words. Nothing of one that is there to be used. */
export function browserSaid(workspace?: Workspace): BrowserSaid | undefined {
  const words = t.ownBrowser
  const own = workspace?.ownBrowser
  if (!workspace?.browser || own?.state === 'unmade') return { text: words.none, missing: true }
  switch (own?.state) {
    case undefined:
      return undefined
    case 'toCome':
      return { text: words.toCome, missing: false }
    case 'coming':
      return { text: own.total ? words.comingAt(Math.floor(((own.done ?? 0) * 100) / own.total)) : words.coming, missing: false }
    case 'failed':
      return { text: words.failed[own.failed ?? 'broken'], missing: true, button: words.again }
    case 'lacks':
      return own.fixable ? { text: words.lacks, missing: true, button: words.install } : { text: words.lacksServer, missing: true, button: words.again }
  }
}
