/**
 * What is offered ready once an account is linked. Each is made as the example of its app is, so
 * nothing here runs anything of its own.
 */
import { newPlan as newAutomation } from '../automations/plan'
import { t } from '../lib/page-texts'
import type { Agent, AgentColor, AutomationEvent, AutomationPlan, RoutinePlan, Workspace } from '../lib/protocol'
import { newId } from '../lib/route'
import { at, fromExample, suited } from '../routines/examples'
import { newPlan } from '../routines/plan'
import { briefWhen } from '../routines/words'

export type Offer = {
  agent: Pick<Agent, 'shape' | 'color'>
  name: string
  /** When it happens, in a few words. */
  when: string
  make: { type: 'putRoutine'; routine: RoutinePlan } | { type: 'putAutomation'; automation: AutomationPlan }
}

type Automated = { name: string; when: string; task: string; condition?: string }

export function offersFor(linked: 'email' | 'agenda', workspace: Workspace): Offer[] {
  // Asked only when the team has a bot.
  const bot = (color: AgentColor) => suited(workspace.agents, color)!

  const routine = (color: AgentColor, plan: RoutinePlan): Offer => ({
    agent: bot(color),
    name: plan.name,
    when: briefWhen(plan.when),
    make: { type: 'putRoutine', routine: { ...plan, agentId: bot(color).id } },
  })

  const automation = (color: AgentColor, event: AutomationEvent, words: Automated, filters?: AutomationPlan['with']): Offer => ({
    agent: bot(color),
    name: words.name,
    when: words.when,
    make: {
      type: 'putAutomation',
      automation: {
        ...newAutomation(newId(), bot(color).id),
        name: words.name,
        event,
        ...(filters && { with: filters }),
        ...(words.condition && { onlyIf: { kind: 'sentence', text: words.condition } as const }),
        steps: [{ agentId: bot(color).id, task: words.task, wait: false }],
      },
    },
  })

  const words = t.linking.offers
  if (linked === 'email') {
    return [
      routine('green', { ...fromExample(workspace, 'mail', newId()), when: at('08:40', [1, 2, 3, 4, 5]) }),
      automation('blue', 'mail_arrived', words.bills),
      automation('orange', 'mail_arrived', words.invites),
    ]
  }
  return [
    routine('violet', fromExample(workspace, 'morning', newId())),
    routine('orange', { ...newPlan(workspace, newId()), ...words.week, when: at('18:00', [7]) }),
    automation('blue', 'event_soon', words.before, { before: '60' }),
  ]
}
