/** Two automations, one of them waiting to be accepted, and what asking about them does in the demo. */
import type { Automation, AutomationQuestion } from '../protocol'
import { at, yesterday } from './data'
import { replaced, without } from './settings'

/** What the approved drawing shows. */
export const drawnAutomations: Automation[] = [
  {
    id: 'escola',
    name: 'Chega e-mail da escola',
    event: 'mail_arrived',
    with: { from: 'Escola do Théo', subject: 'passeio ou reunião' },
    steps: [{ agentId: 'ivo', task: 'resume e avisa', wait: false }],
    ask: 'outside',
    on: true,
    projectId: 'agenda',
    times: 12,
    lastAt: at(9, 30),
    runs: [
      { at: at(9, 30), state: 'done', conversationId: 'agenda' },
      { at: yesterday(18), state: 'failed', reason: 'quotaExceeded', conversationId: 'agenda' },
    ],
  },
  drawn('recibos', 'Mando foto de um recibo', 'tobias', 'anota o gasto', true, { event: 'file_arrived', with: { type: 'image' } }),
  drawn('chuva', 'Chove na hora de sair', 'nina', 'avisa 1 hora antes', true, { event: 'event_soon', with: { before: '60' } }),
  drawn('voo', 'O voo fica mais barato', 'rui', 'manda o link', false, { event: 'mail_arrived', with: { from: 'passagens' } }),
]

function drawn(id: string, name: string, agentId: string, task: string, on: boolean, when: Pick<Automation, 'event' | 'with'>): Automation {
  return { id, name, ...when, steps: [{ agentId, task, wait: false }], ask: 'outside', on, projectId: 'agenda', times: 0, runs: [] }
}

export const demoAutomations: Automation[] = [
  ...drawnAutomations,
  {
    id: 'atrasadas',
    name: 'Lembrar do que atrasou',
    event: 'item_late',
    with: { kind: 'bill' },
    steps: [{ agentId: 'ivo', task: 'diz o que venceu e quanto é', wait: false }],
    ask: 'always',
    on: false,
    proposed: true,
    replaces: 'Contas que vencem',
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
      return list.map((one) => (one.id === question.id ? { ...one, on: question.on, proposed: undefined, replaces: undefined, off: undefined } : one))
    case 'removeAutomation':
      return without(list, question.id)
    default:
      return list
  }
}
