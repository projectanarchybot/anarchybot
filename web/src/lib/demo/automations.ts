/** Two automations, one of them waiting to be accepted, and what asking about them does in the demo. */
import type { Automation, AutomationPast, AutomationQuestion, Automations, RunBack, RunEntry } from '../protocol'
import { at, DAY, yesterday } from './data'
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
      { seq: 2, at: at(9, 30), state: 'done', conversationId: 'agenda' },
      { seq: 1, at: yesterday(18), state: 'failed', reason: 'quotaExceeded', conversationId: 'agenda' },
    ],
  },
  drawn('recibos', 'Mando foto de um recibo', 'tobias', 'anota o gasto', true, { event: 'file_arrived', with: { type: 'image' } }),
  drawn('chuva', 'Chove na hora de sair', 'nina', 'avisa 1 hora antes', true, { event: 'event_soon', with: { before: '60' } }),
  drawn('voo', 'O voo fica mais barato', 'rui', 'manda o link', false, { event: 'mail_arrived', with: { from: 'passagens' } }),
]

function drawn(id: string, name: string, agentId: string, task: string, on: boolean, when: Pick<Automation, 'event' | 'with'>): Automation {
  return { id, name, ...when, steps: [{ agentId, task, wait: false }], ask: 'outside', on, projectId: 'agenda', times: 0, runs: [] }
}

/** What an automation can listen to of the person's. */
export const demoOwn: Pick<Automations, 'watches' | 'places'> = {
  watches: [
    { id: 'matricula', name: 'Página da matrícula', kind: 'page' },
    { id: 'passagem', name: 'Passagem para Recife', kind: 'price' },
  ],
  places: [{ id: 'casa', name: 'Casa' }],
}

/** Three times of "I send a photo of a receipt", one of them already taken back. */
const receipts: Partial<Automation> = {
  times: 3,
  lastAt: at(12, 40),
  runs: [
    { seq: 3, at: at(12, 40), state: 'done' },
    { seq: 2, at: yesterday(19) + 120_000, state: 'done' },
    { seq: 1, at: at(10, 15) - 3 * DAY, state: 'done', undoneAt: at(10, 20) - 3 * DAY },
  ],
}

const spent = (id: string, cents: number): RunEntry => ({
  id,
  kind: 'noted',
  title: 'Mercado',
  itemKind: 'expense',
  amount: { cents, currency: 'BRL' },
  back: 'undo',
})

const DID: Record<number, RunEntry[]> = {
  3: [
    spent('item:mercado:1', 8490),
    { id: 'item:pagar:2', kind: 'changed', title: 'Pagar mercado', itemKind: 'task', back: 'undo' },
    { id: 'deed:1', kind: 'sent', title: 'Recibo do mercado', back: 'never' },
  ],
  2: [spent('item:feira:1', 3200)],
}

export const demoRuns = (list: Automation[], id: string): RunBack[] =>
  (list.find((one) => one.id === id)?.runs ?? []).map(({ seq, undoneAt }) => ({ seq, undoneAt, entries: id === 'recibos' ? (DID[seq] ?? []) : [] }))

/** The list after a run was taken back, and what of it stayed. */
export function takenBack(list: Automation[], id: string, seq: number): { list: Automation[]; left: RunEntry[] } {
  const left = demoRuns(list, id).find((run) => run.seq === seq)?.entries.filter((entry) => entry.back === 'never') ?? []
  const marked = list.map((one) => (one.id === id ? { ...one, runs: one.runs.map((run) => (run.seq === seq ? { ...run, undoneAt: Date.now() } : run)) } : one))
  return { list: marked, left }
}

export function demoPast(): AutomationPast {
  const told = (title: string, at: number, verdict: 'would' | 'no' = 'would') => ({ title, at, verdict })
  return {
    total: 15,
    would: 14,
    maybe: 0,
    entries: [
      told('Passeio do dia 12', yesterday(9) + 1_800_000),
      told('Reunião de pais', at(14, 5) - 2 * DAY),
      told('Cardápio da semana', at(8, 10) - 3 * DAY, 'no'),
      ...Array.from({ length: 12 }, (_, days) => told('Recado da escola', at(9, 0) - (days + 4) * DAY)),
    ],
  }
}

export const demoAutomations: Automation[] = [
  ...drawnAutomations.map((one) => (one.id === 'recibos' ? { ...one, ...receipts } : one)),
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
      // As the server does, what the plan no longer says goes away.
      const unsaid = { with: undefined, onlyIf: undefined, missing: undefined, gather: undefined }
      return replaced(list, { projectId: 'agenda', times: 0, runs: [], ...known, ...unsaid, ...question.automation })
    }
    case 'setAutomation':
      return list.map((one) => (one.id === question.id ? { ...one, on: question.on, proposed: undefined, replaces: undefined, off: undefined } : one))
    case 'removeAutomation':
      return without(list, question.id)
    default:
      return list
  }
}
