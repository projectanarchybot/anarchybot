/** What is under each step of the flow on screen, live while it goes on. */
import { useApp } from '../lib/app.svelte'
import { now } from '../lib/clock.svelte'
import { t } from '../lib/page-texts'
import type { FlowRun, Workspace } from '../lib/protocol'
import { saidOf, type Said } from './flow'
import type { Step } from './path'
import { nodeWords } from './words'

export function saying(source: () => { workspace: Workspace; steps: Step[]; run?: FlowRun }): (index: number) => Said {
  const app = useApp()
  return (index) => {
    const { workspace, steps, run } = source()
    const { agentId } = steps[index]!
    const work = workspace.live?.find((one) => one.conversationId === run?.conversationId && one.activity.agentId === agentId)?.activity
    const since = work?.state === 'working' ? work.since : undefined
    const who = agentId === undefined ? undefined : agentId === '' ? t.chooseBot : app.agent(agentId).name
    return saidOf(steps, index, run?.steps[index], nodeWords(now()), who, since)
  }
}
