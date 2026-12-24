import { stopwatch } from '../lib/format'
import type { Flow, FlowRun, Routine } from '../lib/protocol'
import { t } from '../lib/page-texts'
import { standing } from '../routines/words'
import type { NodeWords } from './flow'
import { progressOf } from './path'

/** The words under the steps, with how long the one being done has taken at `now`. */
export const nodeWords = (now: number): NodeWords => ({
  done: t.flows.ready,
  doing: (since) => (since === undefined ? t.flows.doing : `${t.flows.doing}, ${stopwatch(now - since)}`),
  waiting: t.flows.waiting,
  queued: t.flows.queued,
  lined: t.flows.lined,
  failed: t.flows.notDone,
  late: t.flows.late,
  awaits: t.flows.awaits,
  notTaken: t.flows.notTaken,
  before: t.flows.before,
  you: t.you,
})

export type FlowStanding = { text: string; tone: string }

/** What is said of a flow beside its name. */
export function flowStanding(flow: Flow, run: FlowRun | undefined, routine: Routine | undefined, now: number): FlowStanding {
  const quiet = (text: string): FlowStanding => ({ text, tone: 'text-muted' })
  if (flow.proposed) return { text: t.flows.proposed, tone: 'text-blue-ink' }
  if (run?.steps.some((step) => step.state === 'failed')) return { text: t.flows.notDone, tone: 'text-red-ink' }
  if (run?.steps.some((step) => step.late)) return { text: t.flows.late, tone: 'text-orange-ink' }
  if (run?.waiting) return { text: t.flows.waiting, tone: 'text-orange-ink' }
  if (run) return { text: t.flows.stepOf(...progressOf(run)), tone: 'text-green-ink' }
  if (routine?.when.kind === 'clock' && routine.when.monthDay !== undefined) return quiet(t.flows.day(routine.when.monthDay))
  return quiet(routine ? standing(routine, now) : t.flows.steps(flow.steps.length))
}
