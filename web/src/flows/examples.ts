/** The flows offered ready. Their names and steps are words of the screen. */
import type { AgentColor, Flow, PathStep, Workspace } from '../lib/protocol'
import { t } from '../lib/page-texts'
import { suited } from '../routines/examples'
import { newFlow } from './flow'

export type FlowExample = keyof typeof t.flows.samples

/** Who does each step, by the colour of the bot that suits it, `null` for the person, and the
 * ways of those that do not just go on to the next. */
export const SHAPES: Record<FlowExample, { who: (AgentColor | null)[]; ways?: Record<number, number[]> }> = {
  trip: { who: ['yellow', 'blue', null, 'yellow', 'orange'], ways: { 1: [2, 3], 2: [4] } },
  birthday: { who: ['pink', null, 'orange'] },
  month: { who: ['blue', 'green'] },
}

export const FLOW_EXAMPLES = Object.keys(SHAPES) as FlowExample[]

export function fromSample(workspace: Workspace, key: FlowExample, id: string): Flow {
  const { who, ways } = SHAPES[key]
  const words: { name: string; steps: string[][]; ifs?: string[] } = t.flows.samples[key]
  const steps = who.map((color, position): PathStep => {
    const [title = '', task = ''] = words.steps[position] ?? []
    const to = ways?.[position]
    return {
      agentId: color === null ? undefined : suited(workspace.agents, color)?.id,
      title,
      task,
      wait: false,
      ...(to && { ways: to.map((next, way) => ({ to: next, ...(to.length > 1 && { if: words.ifs?.[way] }) })) }),
    }
  })
  return { ...newFlow(workspace, id), name: words.name, steps }
}
