import { choosable } from '../lib/agents'
import type { Flow, FlowStep, Workspace } from '../lib/protocol'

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
