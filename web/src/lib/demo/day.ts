/** The day of the drawings: a person, not a programmer, with bots that look after their life. */
import type { Agent, Conversation, FlowRun, Home, Request, Workspace } from '../protocol'
import { at, models } from './data'

const bot = (id: string, name: string, role: string, shape: Agent['shape'], color: Agent['color'], freeSince?: number): Agent => ({
  freeSince,
  id,
  name,
  role,
  shape,
  color,
  engine: 'claude',
  model: 'Sonnet 5.6',
})

const bots: Agent[] = [
  bot('lia', 'Lia', 'Organiza', 'petals', 'violet'),
  bot('rui', 'Rui', 'Pesquisas e viagens', 'burst', 'yellow', at(9, 14)),
  bot('ivo', 'Ivo', 'E-mail e mensagens', 'leaf', 'green'),
  bot('tobias', 'Tobias', 'Contas e gastos', 'clover', 'blue'),
  bot('nina', 'Nina', 'Agenda e lembretes', 'arch', 'orange', at(9, 10)),
  bot('dora', 'Dora', 'Casa e compras', 'shield', 'pink'),
]

const trip = ['lia', 'rui', 'tobias', 'nina']

export const dayConversations: Conversation[] = [
  {
    id: 'viagem',
    title: 'Viagem para Recife',
    agentIds: trip,
    hasOlder: false,
    messages: [
      { id: 'viagem-1', at: at(9, 11), text: 'Quero ir para Recife no feriado, até R$ 2.000 para dois.' },
      {
        id: 'viagem-2',
        agentId: 'lia',
        at: at(9, 12),
        text: 'Combinado. Dividi assim:',
        steps: [
          { id: 'ask-rui', kind: 'ask', target: 'Rui', status: 'done' },
          { id: 'ask-tobias', kind: 'ask', target: 'Tobias', status: 'done' },
        ],
      },
      {
        id: 'viagem-3',
        agentId: 'rui',
        at: at(9, 14),
        asked: { agentId: 'lia', task: 'Comparar hotéis e passagens' },
        text: 'Comparei seis hotéis. Estes dois são os melhores:\n\n- **Pousada do Porto**, Boa Viagem, 3 noites: R$ 890\n- **Hotel da Aurora**, Centro, 3 noites: R$ 640',
      },
      { id: 'viagem-4', agentId: 'tobias', at: at(9, 16), asked: { agentId: 'lia', task: 'Conferir se cabe em R$ 2.000' }, text: '', open: true },
    ],
    activities: [{ agentId: 'tobias', state: 'working', writing: true, since: Date.now() - 46_000 }],
  },
]

const send: Request = {
  conversationId: 'escola',
  projectId: 'casa',
  title: 'Responder a escola',
  messageId: 'escola-2',
  agentId: 'ivo',
  at: at(9, 32),
  approval: {
    id: 'escola-envio',
    kind: 'press',
    target: 'Para a escola do Théo',
    reason: 'Bom dia! Confirmo a presença do Théo no passeio de quinta. Ele leva o lanche de casa.',
    expiresAt: Date.now() + 40 * 60_000,
  },
}

const run: FlowRun = {
  id: 'run-viagem',
  flowId: 'viagem',
  conversationId: 'viagem',
  name: 'Viagem para Recife',
  state: 'running',
  step: 1,
  waiting: false,
  steps: [
    { agentId: 'rui', task: 'Pesquisar', wait: false, ways: [{ to: 1 }], state: 'done', taken: 1, tookMs: 120_000 },
    { agentId: 'tobias', task: 'Conferir preço', wait: false, ways: [{ to: 2 }], state: 'doing' },
    { task: 'Escolher', wait: false, ways: [{ to: 3 }], state: 'next' },
    { agentId: 'nina', task: 'Pôr na agenda', wait: false, ways: [], state: 'next' },
  ],
}

export const dayWorkspace: Workspace = {
  project: { id: 'casa', name: 'assistant', path: '~/assistant' },
  projects: [],
  models,
  agents: bots,
  modes: [{ personId: 'owner', advanced: false, assistantId: 'lia', callsMe: 'Marina' }],
  conversations: [
    { id: 'viagem', title: 'Viagem para Recife', agentIds: trip, latest: 'Passo 2 de 4' },
    { id: 'escola', title: 'Responder a escola', agentIds: ['ivo'], latest: 'Posso enviar?', waiting: 1 },
    { id: 'compras', title: 'Lista de compras', agentIds: ['dora'], latest: 'Montando a lista' },
    { id: 'casa', title: 'Casa', agentIds: ['dora', 'nina'], latest: 'Dora monta a lista' },
    { id: 'hoteis', title: 'Comparou 6 hotéis', agentIds: ['rui'], latest: 'Rui terminou' },
    { id: 'dentista', title: 'Marcou o dentista', agentIds: ['nina'], latest: 'Nina terminou' },
  ],
  groups: [{ id: 'casa', projectId: 'casa', name: 'Casa', agentIds: ['dora', 'nina'] }],
  requests: [send],
  runs: [run],
  live: [
    { conversationId: 'viagem', activity: { agentId: 'tobias', state: 'working', writing: true, since: Date.now() - 46_000 } },
    { conversationId: 'compras', activity: { agentId: 'dora', state: 'working', writing: true, since: Date.now() - 20_000 } },
  ],
}

export const dayHome: Omit<Home, 'callsMe'> = {
  ready: [
    { conversationId: 'compras', title: 'Cardápio da semana', agentId: 'dora', at: at(9, 20) },
    { conversationId: 'viagem', title: '6 hotéis comparados', agentId: 'rui', at: at(9, 14), files: true },
    { conversationId: 'escola', title: 'Dentista marcado', agentId: 'nina', at: at(9, 10) },
  ],
  coming: [
    { agentId: 'tobias', name: 'Contas que vencem', at: at(12, 0) },
    { agentId: 'nina', name: 'Resumo da noite', at: at(21, 0) },
  ],
}
