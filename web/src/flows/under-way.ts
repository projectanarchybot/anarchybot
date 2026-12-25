// On its own, apart from the rest of the flows: what a bot is doing is said from the first screen, and only this is needed there.
import type { FlowRun, RunStep } from '../lib/protocol'

/** The steps a run is on: more than one where they began at once. */
export const underWay = (run: FlowRun): RunStep[] => run.steps.filter((step) => step.state === 'doing' || step.state === 'waiting')
