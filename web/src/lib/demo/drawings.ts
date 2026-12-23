/** What the drawings of Rotinas and Fluxos show: the routines of a day, and three flows, one of
 * them going on and one waiting for the person. */
import { nextInLine } from '../../flows/path'
import type { Approval, Conversation, Flow, FlowRun, Routine, Workspace } from '../protocol'
import { at, DAY } from './data'
import { dayConversations, dayWorkspace } from './day'
import { ran, routine } from './routines'

const DAILY = [1, 2, 3, 4, 5, 6, 7]

/** Next is today while the hour has not come, and tomorrow after. */
function atHour(id: string, name: string, agentId: string, time: string, days = DAILY, more: Partial<Routine> = {}): Routine {
  const [hour = 0, minute = 0] = time.split(':').map(Number)
  const today = at(hour, minute)
  const passed = today <= Date.now()
  return routine(id, name, agentId, { kind: 'clock', days, at: time }, {
    projectId: 'casa',
    next: passed ? today + DAY : today,
    ...(passed && { runs: [ran(today, 'done', 'viagem')] }),
    ...more,
  })
}

export const drawnRoutines = (): Routine[] => [
  atHour('emails', 'Resumo do e-mail', 'ivo', '08:40', [1, 2, 3, 4, 5]),
  atHour('remedio', 'Lembrar o remédio', 'nina', '07:30'),
  atHour('contas', 'Contas que vencem', 'tobias', '12:00'),
  atHour('falta', 'O que falta em casa', 'dora', '17:00', [2, 5]),
  atHour('noite', 'Resumo da noite', 'nina', '21:00'),
  atHour('voos', 'Promoções de voo', 'rui', '09:00', [1], { on: false, next: undefined, runs: [] }),
]

export const drawnFlows: Flow[] = [
  {
    id: 'viagem',
    projectId: 'casa',
    name: 'Viagem para Recife',
    steps: [
      { agentId: 'rui', title: 'Comparar hotéis', task: 'Compare hotéis e passagens.', wait: false },
      {
        agentId: 'tobias',
        title: 'Conferir o preço',
        task: 'Confira se cabe em R$ 2.000.',
        wait: false,
        ways: [
          { to: 2, if: 'Se couber no valor' },
          { to: 3, if: 'Se passar do valor' },
        ],
      },
      { title: 'Escolher o hotel', task: 'Escolha o hotel.', wait: false, ways: [{ to: 4 }] },
      { agentId: 'rui', title: 'Achar mais barato', task: 'Procure opções mais baratas.', wait: false },
      { agentId: 'nina', title: 'Pôr na agenda', task: 'Marque os dias da viagem e avise a família no grupo.', wait: true },
    ],
  },
  {
    id: 'aniversario',
    projectId: 'casa',
    name: 'Aniversário do Théo',
    steps: [
      { agentId: 'dora', title: 'Ter ideias', task: 'Sugira três ideias de festa.', wait: false },
      {
        title: 'Escolher a festa',
        task: 'Escolha onde vai ser a festa.',
        wait: false,
        ways: [
          { to: 2, if: 'Em casa' },
          { to: 3, if: 'No parque' },
        ],
      },
      { agentId: 'dora', title: 'Lista de casa', task: 'Faça a lista do que comprar.', wait: false, ways: [] },
      { agentId: 'dora', title: 'Reservar o parque', task: 'Veja como reservar o parque.', wait: false },
    ],
  },
  {
    id: 'mes',
    projectId: 'casa',
    name: 'Fechar o mês',
    steps: [{ agentId: 'tobias', task: 'Junte o que entrou e saiu no mês.', wait: false }],
  },
]

const monthly = routine('mes', 'Fechar o mês', 'tobias', { kind: 'clock', days: [], at: '18:00', monthDay: 31 }, { projectId: 'casa', flowId: 'mes', next: at(18, 0) + 9 * DAY })

function running(flow: Flow, conversationId: string, step: number, waiting: boolean): FlowRun {
  return {
    id: `run-${flow.id}`,
    flowId: flow.id,
    conversationId,
    name: flow.name,
    state: 'running',
    step,
    waiting,
    steps: flow.steps.map((one, position) => {
      const ways = one.ways ?? nextInLine(position, flow.steps.length)
      if (position < step) return { ...one, ways, state: 'done', taken: ways[0]?.to, tookMs: 120_000 }
      return { ...one, ways, state: position > step ? 'next' : waiting ? 'waiting' : 'doing' }
    }),
  }
}

/** The one that runs a flow, told where the flows are. */
export const drawnMonthly: Routine[] = [monthly]

const whichParty: Approval = { id: 'festa', kind: 'step', target: 'Escolha onde vai ser a festa.', expiresAt: Date.now() + 7 * DAY }

export const drawnConversations: Conversation[] = [
  ...dayConversations,
  {
    id: 'aniversario',
    title: 'Aniversário do Théo',
    agentIds: ['dora'],
    hasOlder: false,
    messages: [
      { id: 'festa-1', at: at(9, 2), text: 'Quero fazer a festa do Théo.' },
      { id: 'festa-2', agentId: 'dora', at: at(9, 3), text: '', approval: whichParty },
    ],
    activities: [],
  },
]

export const drawnWorkspace: Workspace = {
  ...dayWorkspace,
  conversations: [...dayWorkspace.conversations, { id: 'aniversario', title: 'Aniversário do Théo', agentIds: ['dora'], latest: 'Espera você', waiting: 1 }],
  requests: [
    ...dayWorkspace.requests,
    { conversationId: 'aniversario', projectId: 'casa', title: 'Aniversário do Théo', messageId: 'festa-2', agentId: 'dora', at: at(9, 3), approval: whichParty },
  ],
  runs: [running(drawnFlows[0]!, 'viagem', 1, false), running(drawnFlows[1]!, 'aniversario', 1, true)],
}
