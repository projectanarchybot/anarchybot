/** Two automations, one of them waiting to be accepted, and what asking about them does in the demo. */
import type { Automation, AutomationQuestion } from '../protocol'
import { at, yesterday } from './data'
import { replaced, without } from './settings'

export const demoAutomations: Automation[] = [
  {
    id: 'recibos',
    name: 'Guardar recibos',
    event: 'file_arrived',
    with: { type: 'image' },
    onlyIf: { kind: 'sentence', text: 'a foto é de um recibo' },
    steps: [{ agentId: 'nina', task: 'Anote o valor e a data nas contas.', wait: false }],
    ask: 'outside',
    on: true,
    projectId: 'agenda',
    times: 2,
    lastAt: at(9, 0),
    runs: [{ at: at(9, 0), state: 'done', conversationId: 'agenda' }, { at: yesterday(18), state: 'skipped' }],
  },
  {
    id: 'atrasadas',
    name: 'Lembrar do que atrasou',
    event: 'item_late',
    with: { kind: 'bill' },
    steps: [{ agentId: 'ivo', task: 'Diga o que venceu e quanto é.', wait: false }],
    ask: 'always',
    on: false,
    proposed: true,
    projectId: 'agenda',
    times: 0,
    runs: [],
  },
]

export function changeAutomations(list: Automation[], question: AutomationQuestion): Automation[] {
  switch (question.type) {
    case 'putAutomation': {
      const known = list.find((one) => one.id === question.automation.id)
      return replaced(list, { projectId: 'agenda', times: 0, runs: [], ...known, ...question.automation })
    }
    case 'setAutomation':
      return list.map((one) => (one.id === question.id ? { ...one, on: question.on, proposed: undefined, off: undefined } : one))
    case 'removeAutomation':
      return without(list, question.id)
    default:
      return list
  }
}
