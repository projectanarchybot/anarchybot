/** What the drawings of Rotinas and Fluxos show: the routines of a day, what they and the bots are
 * to come back to, and three flows, one of them going on and one waiting for the person. */
import { nextInLine } from '../../flows/path'
import type { Approval, Conversation, Flow, FlowRun, Home, Routine, Wait, Workspace } from '../protocol'
import { at, DAY } from './data'
import type { Versions } from './flows'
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

/** The drawing of the rules of a routine: one of them has all three, and found nothing new today. */
export const ruledRoutines = (): Routine[] => [
  atHour('emails', 'Resumo do e-mail', 'ivo', '08:40', [1, 2, 3, 4, 5]),
  atHour('passagem', 'Preço da passagem', 'rui', '09:00', DAILY, {
    task: 'Veja o preço da passagem para Recife no feriado.',
    onlyNews: true,
    check: { when: 'page_changed', of: 'viagens.example/recife' },
    until: '2027-02-14',
    runs: [{ ...ran(at(9, 0), 'done', 'viagem'), quiet: true }],
  }),
  atHour('contas', 'Contas que vencem', 'tobias', '12:00'),
  atHour('falta', 'O que falta em casa', 'dora', '17:00', [2, 5]),
]

const left = (id: string, agentId: string, note: string, until: number, more: Partial<Wait> = {}): Wait => ({ id, conversationId: 'casa', agentId, note, until, createdAt: at(9, 0), ...more })

/** What the same drawing shows the bots will come back to. */
export const drawnWaits = (): Wait[] => [
  left('boleto', 'nina', 'Ver se o boleto chegou', at(18, 0), { conversationId: 'contas' }),
  left('inscricao', 'rui', 'Avisar quando abrir a inscrição', at(9, 0) + 24 * DAY, { when: 'page_changed', of: 'curso.example/inscricao' }),
  left('compras', 'ivo', 'Contar quando a lista de compras acabar', at(9, 0) + 5 * DAY, { when: 'conversation_ended', of: 'Lista de compras' }),
]

export const ruledWorkspace: Workspace = {
  ...dayWorkspace,
  conversations: [...dayWorkspace.conversations, { id: 'contas', title: 'Contas de casa', agentIds: ['nina'], latest: 'Vendo o boleto' }],
  requests: [],
  runs: [],
  live: [],
}

/** The drawing of the question after long with nobody there: every bot rests. */
export const awayWorkspace: Workspace = {
  ...ruledWorkspace,
  agents: ['lia', 'ivo', 'tobias', 'dora', 'rui', 'nina'].map((id) => ({ ...dayWorkspace.agents.find((one) => one.id === id)!, freeSince: undefined })),
}

export const drawnAway = (): NonNullable<Home['away']> => ({ days: 14, routines: 4, pausesAt: at(10, 0) + DAY })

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
    { conversationId: 'aniversario', projectId: 'casa', title: 'Aniversário do Théo', messageId: 'festa-2', agentId: 'dora', at: at(9, 3), approval: whichParty },
  ],
  runs: [running(drawnFlows[0]!, 'viagem', 1, false), running(drawnFlows[1]!, 'aniversario', 1, true)],
}

type Drawn = { workspace: Workspace; flows: Flow[]; versions: Versions }

const party: Flow = {
  id: 'festa',
  projectId: 'casa',
  name: 'Festa do Théo',
  steps: [
    { agentId: 'nina', title: 'Escolher o dia', task: 'Veja na agenda um sábado livre.', wait: false, ways: [{ to: 1 }, { to: 2 }, { to: 3 }] },
    { agentId: 'rui', title: 'Preço do salão', task: 'Veja o preço do salão.', wait: false, ways: [{ to: 4 }] },
    { agentId: 'dora', title: 'Comida e bolo', task: 'Peça o preço da comida e do bolo.', wait: false, ways: [{ to: 4 }] },
    { agentId: 'ivo', title: 'Lista de convidados', task: 'Monte a lista de convidados.', wait: false, ways: [{ to: 4 }] },
    { agentId: 'lia', title: 'Juntar tudo', task: 'Junte preços e convidados numa conta só.', wait: false },
    {
      agentId: 'tobias',
      title: 'Conferir a conta',
      task: 'Veja se tudo cabe em R$ 1.500.',
      wait: false,
      back: { to: 4, times: 3 },
      deadline: { minutes: 120, then: 'tell' },
    },
  ],
}

/** The drawing of steps at once, with the party going on and how it was saved before. */
export function drawnTogether(): Drawn {
  const [trip, , month] = drawnFlows
  const state = ['done', 'doing', 'doing', 'done', 'next', 'next'] as const
  const run: FlowRun = {
    id: 'run-festa',
    flowId: party.id,
    conversationId: 'festa',
    name: party.name,
    state: 'running',
    step: 1,
    waiting: false,
    steps: party.steps.map((one, position) => ({ ...one, ways: one.ways ?? nextInLine(position, party.steps.length), state: state[position]! })),
  }
  const at = (agentId: string, seconds: number) => ({ conversationId: 'festa', activity: { agentId, state: 'working' as const, since: Date.now() - seconds * 1000 } })
  /** The party as a plain line of some of its steps, as it was before. */
  const line = (...kept: number[]) => kept.map((position) => ({ ...party.steps[position]!, ways: undefined, back: undefined, deadline: undefined }))
  const saved = (number: number, days: number, steps: Flow['steps'], by?: string) => ({ number, at: Date.now() - days * DAY, mine: by === undefined, by, name: party.name, steps })
  return {
    workspace: { ...drawnWorkspace, requests: [], runs: [run], live: [at('rui', 46), at('dora', 31)] },
    flows: [party, trip!, month!],
    versions: new Map([
      [party.id, [saved(4, 0, party.steps), saved(3, 1, line(0, 1, 2, 3, 4, 5), 'Lia'), saved(2, 3, line(0, 1, 2, 3, 4)), saved(1, 3, line(0, 1, 2, 4))]],
    ]),
  }
}

/** A step that failed, one past its deadline and a flow done for each client. */
export function drawnTrouble(): Drawn {
  const single = (id: string, name: string, step: Flow['steps'][number]): Flow => ({ id, projectId: 'casa', name, steps: [step] })
  const hall = single('salao', 'Festa da Bia', { agentId: 'rui', title: 'Preço do salão', task: 'Veja o preço do salão.', wait: false })
  const food = single('comida', 'Almoço de domingo', { agentId: 'dora', title: 'Comida e bolo', task: 'Peça o preço.', wait: false, deadline: { minutes: 120, then: 'tell' } })
  const clients = single('clientes', 'Cobrar clientes', { agentId: 'ivo', title: 'Escrever a mensagem', task: 'Escreva a mensagem de cobrança.', wait: false })
  const stopped = (flow: Flow, state: FlowRun['state'], more: Partial<FlowRun['steps'][number]>): FlowRun => ({
    id: `run-${flow.id}`,
    flowId: flow.id,
    conversationId: flow.id,
    name: flow.name,
    state,
    step: 0,
    waiting: false,
    steps: [{ ...flow.steps[0]!, ways: [], state: 'doing', ...more }],
  })
  return {
    workspace: {
      ...drawnWorkspace,
      requests: [],
      runs: [stopped(hall, 'failed', { state: 'failed', why: 'overloaded', tried: true, heir: 'tobias' }), stopped(food, 'running', { late: true, heir: 'rui' })],
      batches: [
        {
          id: 'lote',
          flowId: clients.id,
          name: 'Clientes de dezembro',
          state: 'running',
          total: 24,
          done: 13,
          passed: 1,
          failed: 0,
          itemMs: 135_000,
          atOnce: 3,
          items: [
            { label: 'Padaria do Zé', state: 'on', conversationId: 'padaria', step: 'Escrever a mensagem' },
            { label: 'Ótica Luz', state: 'off', why: 'Sem telefone na linha' },
          ],
        },
      ],
    },
    flows: [hall, food, clients],
    versions: new Map(),
  }
}
