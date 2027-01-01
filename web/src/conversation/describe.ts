import { underWay } from '../flows/under-way'
import { atWork } from '../lib/agents'
import { now } from '../lib/clock.svelte'
import { comingAt, duration, usd } from '../lib/format'
import type { Activity, Agent, Approval, Doing, Step, Workspace } from '../lib/protocol'
import type { BotState } from '../lib/state'
import { engineName, t } from '../lib/texts'

/** What is being done, was done, or was not: "Lendo a.rs", "Leu a.rs", "Ler a.rs". */
export function doing({ kind, target }: Doing, status: Step['status'] = 'running'): string {
  const [now, past, plain] = t.step[kind]
  return `${status === 'running' ? now : status === 'done' ? past : plain} ${target}`
}

/** A request that sends something out is asked about as such; the others by what they do. */
export const sends = ({ kind, target }: Doing): boolean => kind === 'press' || target === 'tell_waiting'
/**
 * Answered with a yes or a no that may be said of several at once, or for good. The others are done
 * by the person, take a word along or something written, or ask each time.
 */
const BY_ITSELF: Doing['kind'][] = ['handover', 'step', 'signIn', 'pay', 'details', 'location', 'confirm', 'password', 'certificate']
export const yesOrNo = ({ kind }: Doing): boolean => !BY_ITSELF.includes(kind)
/** Whether a yes may be given to it with others: the server says which may not. */
export const together = (approval: Approval): boolean => yesOrNo(approval) && approval.weight === undefined
export const asking = (approval: Doing): string => (sends(approval) ? t.mayISend : t.requestNames[approval.kind])

/** The part of a running flow a bot is doing now. */
function partOf(workspace: Workspace | undefined, agentId: string): string | undefined {
  const step = workspace?.runs?.flatMap((run) => (run.state === 'running' ? underWay(run) : [])).find((one) => one.agentId === agentId)
  return step && (step.title ?? step.task)
}

/** What a bot at work is at: its step, or else its part of a flow, or else the subject. */
export function atIt(workspace: Workspace, agentId: string): string | undefined {
  const working = atWork(workspace, agentId)
  if (!working) return undefined
  return working.step ? doing(working.step) : (partOf(workspace, agentId) ?? working.title)
}

/**
 * What is said of a bot beside its face: what waits, what it does now, or else the subject it last
 * finished. `subject` is absent where its role says more.
 */
export function lineOf(workspace: Workspace, agentId: string, state: BotState, subject?: string): string | undefined {
  const waiting = workspace.requests.find((one) => one.agentId === agentId)
  if (waiting) return asking(waiting.approval)
  const now = atIt(workspace, agentId)
  if (now) return now
  return state === 'working' || state === 'thinking' ? t.botState[state] : subject
}

/**
 * The two lines of the pill: who is doing what, and the detail below. `coming`: whether words are
 * coming, where the conversation on screen knows better than the server's last word of it.
 */
export function describe(
  activity: Activity,
  agentOf: (agentId: string) => Agent,
  workspace?: Workspace,
  coming?: boolean,
): { title: string; detail: string } {
  const agent = agentOf(activity.agentId)
  const { name } = agent
  switch (activity.state) {
    case 'working': {
      const detail = partOf(workspace, activity.agentId) ?? ''
      if (!activity.step) return { title: ((coming ?? activity.writing) ? t.pill.writing : t.pill.thinking)(name), detail }
      const what = doing(activity.step)
      return { title: t.pill.doing(name, what.charAt(0).toLocaleLowerCase(t.language) + what.slice(1)), detail }
    }
    case 'queued': {
      const after = activity.afterAgentId
      return { title: t.pill.queued(name), detail: after === undefined ? '' : t.pill.startsAfter(agentOf(after).name) }
    }
    case 'waiting':
      return { title: t.pill.waiting(name), detail: t.requestNames[activity.approval.kind] }
    case 'done':
      return { title: t.pill.done(name), detail: t.pill.took(duration(activity.tookMs)) }
    case 'stopped':
      return { title: t.pill.stopped(name), detail: t.pill.youStopped }
    case 'paused':
      return {
        title: (activity.down ? t.pill.serviceDown : activity.kept ? t.pill.keptForYou : t.pill.paused)(name),
        detail: t.pill.backAt(comingAt(activity.until, now())),
      }
    case 'held':
      return { title: t.pill.held(name), detail: t.pill.backAt(comingAt(activity.until, now())) }
    case 'failed': {
      const detail =
        activity.resetsAt === undefined
          ? t.pill.failure[activity.kind](engineName(agent, workspace), activity.message)
          : t.pill.limitBackAt(comingAt(activity.resetsAt, now()))
      // One that went round had already answered part of it.
      return { title: (activity.kind === 'repeating' ? t.pill.stopped : t.pill.failed)(name), detail }
    }
    case 'limit': {
      const ofAsker = activity.of === 'you'
      const ofMonth = ofAsker ? t.pill.limitOfAsker : activity.of === 'all' ? t.pill.limitOfAll : t.pill.limit
      const ofDay = activity.of === 'all' ? t.pill.limitOfAllDay : t.pill.limitOfDay
      const limit = activity.day ? ofDay : ofMonth
      const { usedUsd, limitUsd, estimated } = activity
      const told = usedUsd !== undefined && limitUsd !== undefined
      return { title: limit(name), detail: told ? t.pill.limitValue(usd(usedUsd, estimated), usd(limitUsd)) : '' }
    }
  }
}
