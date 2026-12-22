import { choosable } from '../lib/agents'
import type { Agent, Flow, FlowRun, FlowStep, Workspace } from '../lib/protocol'
import type { StripItem } from '../ui/strip'

/** The most steps a flow has. */
export const MOST_STEPS = 12

export const newStep = ({ agents }: Workspace): FlowStep => ({ agentId: choosable(agents)[0]?.id ?? '', task: '', wait: false })

export const newFlow = (workspace: Workspace, id: string): Flow => ({
  id,
  projectId: workspace.project?.id ?? '',
  name: '',
  steps: [newStep(workspace)],
})

/** Where a step of a run stands. */
export function markOf({ step }: FlowRun, index: number): StripItem['state'] {
  if (index < step) return 'done'
  return index === step ? 'now' : 'later'
}

export type StripWords = { done: string; now: string; waiting: string; later: string; approve: string; yourTurn: string; failed: string; stopped: string }

/** The run as a strip: what is done at each step and by whom, and the person where they are asked. */
export function stripOf(run: FlowRun, agent: (id: string) => Agent, words: StripWords, live: Workspace['live'] = []): StripItem[] {
  return run.steps.flatMap((step, index) => {
    const state = markOf(run, index)
    const waiting = state === 'now' && run.waiting
    // A flow that is over did not get past this step, and says so instead of claiming it is at it.
    const over = state === 'now' && run.state !== 'running' ? words[run.state === 'failed' ? 'failed' : 'stopped'] : undefined
    const sub = over ?? (waiting ? words.waiting : words[state])
    const since =
      state === 'now' && !waiting && !over
        ? live.find((one) => one.conversationId === run.conversationId && one.activity.agentId === step.agentId && one.activity.state === 'working')?.activity
        : undefined
    const own: StripItem = { agent: agent(step.agentId), label: step.task, sub, state, waiting, ...(since?.state === 'working' && { since: since.since }) }
    if (!step.wait) return [own]
    const asked: StripItem = state === 'later' ? { label: words.approve, sub: words.yourTurn, state } : { label: words.approve, sub: words.done, state: 'done' }
    return [asked, own]
  })
}
