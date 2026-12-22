import { now } from '../lib/clock.svelte'
import { comingAt, duration, usd } from '../lib/format'
import type { Activity, Agent, Doing, Step } from '../lib/protocol'
import { engineNames, t } from '../lib/texts'

/** What is being done, was done, or was not: "Lendo a.rs", "Leu a.rs", "Ler a.rs". */
export function doing({ kind, target }: Doing, status: Step['status'] = 'running'): string {
  const [now, past, plain] = t.step[kind]
  return `${status === 'running' ? now : status === 'done' ? past : plain} ${target}`
}

/** The two lines of the pill: the detail on top, who and what below. */
export function describe(activity: Activity, agentOf: (agentId: string) => Agent): { top: string; bottom: string } {
  const { name, engine } = agentOf(activity.agentId)
  switch (activity.state) {
    case 'working':
      return { top: activity.step ? doing(activity.step) : t.pill.writing, bottom: t.pill.working(name) }
    case 'queued': {
      const after = activity.afterAgentId
      return { top: after === undefined ? '' : t.pill.startsAfter(agentOf(after).name), bottom: t.pill.queued(name) }
    }
    case 'waiting':
      return { top: t.requestNames[activity.approval.kind], bottom: t.pill.waiting(name) }
    case 'done':
      return { top: t.pill.took(duration(activity.tookMs)), bottom: t.pill.done(name) }
    case 'stopped':
      return { top: t.pill.youStopped, bottom: t.pill.stopped(name) }
    case 'paused':
      return { top: t.pill.backAt(comingAt(activity.until, now())), bottom: t.pill.paused(name) }
    case 'failed': {
      const top =
        activity.resetsAt === undefined
          ? t.pill.failure[activity.kind](engineNames[engine], activity.message)
          : t.pill.limitBackAt(comingAt(activity.resetsAt, now()))
      return { top, bottom: t.pill.failed(name) }
    }
    case 'limit': {
      const limit = activity.of === 'all' ? t.pill.limitOfAll : t.pill.limit
      return { top: t.pill.limitValue(usd(activity.usedUsd, activity.estimated), usd(activity.limitUsd)), bottom: limit(name) }
    }
  }
}
