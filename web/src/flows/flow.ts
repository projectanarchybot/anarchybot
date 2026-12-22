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

/** The run as a strip: who does each step, and the person where they are asked before it. */
export function stripOf(run: FlowRun, agent: (id: string) => Agent, you: string, approve: string): StripItem[] {
  return run.steps.flatMap((step, index) => {
    const state = markOf(run, index)
    const bot = agent(step.agentId)
    const own: StripItem = { agent: bot, label: bot.name, sub: step.task, state }
    if (!step.wait) return [own]
    return [{ label: you, sub: approve, state: state === 'later' ? state : 'done' }, own]
  })
}
