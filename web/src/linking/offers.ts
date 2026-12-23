/**
 * What is offered ready once an account is linked. Each is made as the example of its app is, so
 * nothing here runs anything of its own, and none chooses a bot: the person does.
 */
import { readyPlan } from '../automations/plan'
import { t } from '../lib/page-texts'
import type { AgentColor, AutomationEvent, AutomationPlan, RoutinePlan, Workspace } from '../lib/protocol'
import { newId } from '../lib/route'
import { at, fromExample } from '../routines/examples'
import { newPlan } from '../routines/plan'
import { briefWhen } from '../routines/words'

export type Offer = {
  /** Of the face on its line, which is of no bot of the team. */
  color: AgentColor
  name: string
  /** When it happens, in a few words. */
  when: string
  make: (agentId: string) => { type: 'putRoutine'; routine: RoutinePlan } | { type: 'putAutomation'; automation: AutomationPlan }
}

type Automated = { name: string; when: string; task: string; condition?: string }

export function offersFor(linked: 'email' | 'agenda', workspace: Workspace): Offer[] {
  const routine = (color: AgentColor, plan: RoutinePlan): Offer => ({
    color,
    name: plan.name,
    when: briefWhen(plan.when),
    make: (agentId) => ({ type: 'putRoutine', routine: { ...plan, agentId } }),
  })

  const automation = (color: AgentColor, event: AutomationEvent, words: Automated, filters?: AutomationPlan['with']): Offer => {
    // Made once, so that asking again after a failure changes the same one.
    const id = newId()
    return {
      color,
      name: words.name,
      when: words.when,
      make: (agentId) => ({ type: 'putAutomation', automation: readyPlan(id, agentId, event, words, filters) }),
    }
  }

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
