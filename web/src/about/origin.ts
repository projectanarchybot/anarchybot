/** How a sentence, its subject and where it came from are said and drawn, the same on every part. */
import type { App } from '../lib/app.svelte'
import { monthSaid } from '../lib/page-format'
import { t } from '../lib/page-texts'
import type { AgentColor, Fact, FactSubject } from '../lib/protocol'
import type { IconSource } from '../ui/icons'
import { more } from '../ui/moreIcons'

/** How long the way back from forgetting stays in sight. */
export const UNDO_STAYS_MS = 8000

/** In the order the parts are read. */
export const SUBJECTS: Record<FactSubject, { icon: IconSource; tone: AgentColor | 'red' }> = {
  family: { icon: 'users', tone: 'orange' },
  way: { icon: more.sunMoon, tone: 'blue' },
  home: { icon: 'house', tone: 'violet' },
  work: { icon: more.luggage, tone: 'green' },
  health: { icon: 'heartPulse', tone: 'red' },
  money: { icon: 'wallet', tone: 'green' },
  other: { icon: 'sparkle', tone: 'violet' },
}

type Learnt = Pick<Fact, 'origin' | 'at' | 'agentId'> & Partial<Pick<Fact, 'former' | 'conversation' | 'sourceTaken'>>

/** Where a sentence came from, or what it was before. `brief` where there is little room. */
export function originOf({ origin, at, agentId, former, conversation, sourceTaken }: Learnt, app: App, now: number, brief = false): string {
  if (former) return t.about.wasUntil(former.text, monthSaid(former.until, now))
  if (sourceTaken) return t.said.fromTaken
  switch (origin) {
    case 'told':
      return t.about.told(monthSaid(at, now))
    case 'calendar':
      return t.about.fromCalendar
    case 'correction':
      return t.about.fromCorrections
    case 'document':
      return t.about.fromDocument
    case 'imported':
      return t.about.imported
    case 'guess':
      return t.about.noticed(app.agent(agentId).name, brief ? undefined : conversation?.title)
  }
}
