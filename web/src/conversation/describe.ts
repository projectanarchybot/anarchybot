import { duration, usd } from '../lib/format'
import type { Activity, Agent } from '../lib/protocol'
import { engineNames, t } from '../lib/texts'

/** The two lines of the pill: the detail on top, who and what below. */
export function describe(activity: Activity, agentOf: (agentId: string) => Agent): { top: string; bottom: string } {
  const { name, engine } = agentOf(activity.agentId)
  switch (activity.state) {
    case 'working':
      return { top: activity.detail ?? t.pill.writing, bottom: t.pill.working(name, activity.task) }
    case 'queued': {
      const after = activity.afterAgentId
      return { top: after === undefined ? '' : t.pill.startsAfter(agentOf(after).name), bottom: t.pill.queued(name) }
    }
    case 'waiting':
      return { top: activity.detail, bottom: t.pill.waiting(name) }
    case 'done':
      return { top: t.pill.took(duration(activity.tookMs)), bottom: t.pill.done(name) }
    case 'stopped':
      return { top: t.pill.youStopped, bottom: t.pill.stopped(name) }
    case 'failed':
      return { top: t.pill.failure[activity.kind](engineNames[engine], activity.message), bottom: t.pill.failed(name) }
    case 'limit':
      return { top: t.pill.limitValue(usd(activity.usedUsd), usd(activity.limitUsd)), bottom: t.pill.limit(name) }
  }
}
