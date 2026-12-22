import { duration, usd } from '../lib/format'
import type { Activity } from '../lib/protocol'
import { t } from '../lib/texts'

/** The two lines of the pill: the detail on top, who and what below. */
export function describe(activity: Activity, nameOf: (agentId: string) => string): { top: string; bottom: string } {
  const name = nameOf(activity.agentId)
  switch (activity.state) {
    case 'working':
      return { top: activity.detail, bottom: t.pill.working(name, activity.task) }
    case 'queued':
      return { top: t.pill.startsAfter(nameOf(activity.afterAgentId)), bottom: t.pill.queued(name) }
    case 'waiting':
      return { top: activity.detail, bottom: t.pill.waiting(name) }
    case 'done':
      return { top: t.pill.took(duration(activity.tookMs)), bottom: t.pill.done(name) }
    case 'stopped':
      return { top: t.pill.youStopped, bottom: t.pill.stopped(name) }
    case 'failed':
      return { top: activity.reason, bottom: t.pill.failed(name) }
    case 'limit':
      return { top: t.pill.limitValue(usd(activity.usedUsd), usd(activity.limitUsd)), bottom: t.pill.limit(name) }
  }
}
