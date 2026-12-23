import { choosable } from '../lib/agents'
import type { Agent, Flow, FlowRun, FlowStep, PathStep, RunStep, Way, Workspace } from '../lib/protocol'
import type { BotState } from '../lib/state'
import type { StripItem } from '../ui/strip'

/** The most steps a flow has. */
export const MOST_STEPS = 12

export const newStep = ({ agents }: Workspace): FlowStep => ({ agentId: choosable(agents)[0]?.id ?? '', task: '', wait: false })

/** Those that may be run: what a bot proposed waits for a place to be accepted in. */
export const accepted = (flows: Flow[]): Flow[] => flows.filter((flow) => !flow.proposed)

export const newFlow = (workspace: Workspace, id: string): Flow => ({
  id,
  projectId: workspace.project?.id ?? '',
  name: '',
  steps: [newStep(workspace)],
})

/** Where a step of a run stands. */
export function markOf({ steps }: FlowRun, index: number): StripItem['state'] {
  const state = steps[index]?.state
  if (state === 'done') return 'done'
  return state === 'doing' || state === 'waiting' ? 'now' : 'later'
}

export type StripWords = { done: string; now: string; waiting: string; later: string; approve: string; yourTurn: string; failed: string; stopped: string }

/** The run as a strip: what is done at each step and by whom, and the person where it is their turn. */
export function stripOf(run: FlowRun, agent: (id: string) => Agent, words: StripWords, live: Workspace['live'] = []): StripItem[] {
  return run.steps.flatMap((step, index): StripItem[] => {
    // A way the run did not go has no place in where it stands.
    if (step.state === 'notTaken') return []
    const label = step.title ?? step.task
    const state = markOf(run, index)
    const waiting = step.state === 'waiting'
    // A flow that is over did not get past this step, and says so instead of claiming it is at it.
    const over = state === 'now' && run.state !== 'running' ? words[run.state === 'failed' ? 'failed' : 'stopped'] : undefined
    const sub = over ?? (waiting ? words.waiting : words[state])
    const { agentId } = step
    if (agentId === undefined) return [{ label, sub: state === 'later' ? words.yourTurn : sub, state, waiting }]
    const work = live.find((one) => one.conversationId === run.conversationId && one.activity.agentId === agentId)?.activity
    const own: StripItem = { agent: agent(agentId), label, sub, state, ...(state === 'now' && !over && work?.state === 'working' && { since: work.since }) }
    if (!step.wait) return [{ ...own, waiting }]
    // What it waits for before starting is the person, who comes before it.
    if (waiting) {
      return [
        { label: words.approve, sub: over ?? words.waiting, state, waiting },
        { ...own, sub: words.later, state: 'later' },
      ]
    }
    const before: StripItem = state === 'later' ? { label: words.approve, sub: words.yourTurn, state } : { label: words.approve, sub: words.done, state: 'done' }
    return [before, own]
  })
}

/** What a way says where it is one of several: the words that lead to this step. */
export const ifOf = (steps: { ways?: Way[] }[], to: number): string | undefined =>
  steps.flatMap(({ ways = [] }) => (ways.length > 1 ? ways : [])).find((way) => way.to === to)?.if

/** A step is called by its title, or else by what is to be done in it. */
export const stepName = ({ title, task }: PathStep, unnamed: string): string => title ?? (task.trim() || unnamed)

export type NodeWords = { done: string; doing: (since?: number) => string; waiting: string; queued: string; notTaken: string; before: string; you: string }

export type Said = { text: string; tone: string; state: BotState }

/** What is written under a step, how it is coloured and what the eyes of its bot say. `run` while it goes on. */
export function saidOf(steps: PathStep[], index: number, run: RunStep | undefined, words: NodeWords, who?: string, since?: number): Said {
  const when = ifOf(steps, index)
  const quiet = (text: string): Said => ({ text, tone: 'text-muted', state: 'resting' })
  switch (run?.state) {
    case 'done':
      return { text: words.done, tone: 'text-blue-ink', state: 'done' }
    case 'doing':
      return { text: words.doing(since), tone: 'text-green-ink', state: 'working' }
    case 'waiting':
      return { text: words.waiting, tone: 'text-orange-ink', state: 'waiting' }
    case 'next':
      return quiet(when ?? words.queued)
    case 'notTaken':
      return quiet(when ?? words.notTaken)
    default:
      return quiet(when ?? (steps[index]?.wait ? words.before : (who ?? words.you)))
  }
}
