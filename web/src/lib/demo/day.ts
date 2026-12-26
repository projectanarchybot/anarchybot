/** The day of the drawings: a person, not a programmer, with bots that look after their life. */
import type { Agent, Approval, Conversation, FlowRun, Home, Message, Request, Workspace } from '../protocol'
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

/** The same day when one bot asks for more than one thing at once. */
const askedToSend = (id: string, target: string, reason: string): Request => ({
  ...send,
  title: 'E-mails de hoje',
  approval: { ...send.approval, id, target, reason },
})

const mailRequests = [
  askedToSend('escola-envio', 'Responder à escola do Théo', 'Confirmo a presença na reunião de quinta, às 18:00.'),
  askedToSend('clinica-envio', 'Responder à Clínica Sorriso', 'Pode ser terça, às 10:30. Obrigada!'),
  askedToSend('loja-envio', 'Responder à Loja Aurora', 'Recebi o pedido. Falta só a nota fiscal.'),
]

/** A serious one beside them, which no list answers together. */
const van: Request = {
  conversationId: 'viagem',
  projectId: 'casa',
  title: 'Viagem para Recife',
  messageId: 'viagem-van',
  agentId: 'tobias',
  at: at(9, 33),
  approval: { id: 'van-pagar', kind: 'confirm', target: 'Pagar', reason: 'Pagar R$ 320 pela van?', command: 'Cartão: final 4021\nValor: R$ 320', expiresAt: Date.now() + 40 * 60_000, weight: 'hold' },
}

/** What was already answered that morning, each said short where it was asked. */
const settled = (id: string, approval: Omit<Approval, 'id' | 'expiresAt'>, minute: number): Message => ({
  id: `escola-${id}`,
  agentId: 'ivo',
  at: at(9, minute),
  text: 'Pronto.',
  approval: { id, expiresAt: at(10, minute), ...approval },
})

const mail: Conversation = {
  id: 'escola',
  title: 'E-mails de hoje',
  agentIds: ['ivo'],
  hasOlder: false,
  messages: [
    settled('enviada', { kind: 'press', target: 'Resposta para a escola', answer: 'once', worked: true, origin: { from: 'routine', name: 'E-mails da manhã' } }, 2),
    settled('falhou', { kind: 'confirm', target: 'Pagar', reason: 'Pagar a van', answer: 'once', worked: false, origin: { from: 'person', person: 'owner', at: at(9, 2) } }, 3),
    settled('recusada', { kind: 'command', target: 'Arquivar promoções', answer: 'refuse', origin: { from: 'flow', name: 'Limpeza' } }, 4),
    { id: 'escola-1', at: at(9, 28), text: 'Responda os e-mails de hoje.' },
    {
      id: 'escola-2',
      agentId: 'ivo',
      at: at(9, 32),
      text: 'Li os 14 e-mails de hoje. Três pedem resposta e deixei os textos prontos.\n\nSó envio com o seu sim.',
      approval: mailRequests[0]?.approval,
    },
  ],
  activities: [{ agentId: 'ivo', state: 'waiting', since: at(9, 32), messageId: 'escola-2', approval: { kind: 'press', target: 'Responder à escola do Théo' } }],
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

export const askingConversations: Conversation[] = [mail]
export const askingWorkspace: Workspace = {
  ...dayWorkspace,
  conversations: dayWorkspace.conversations.map((one) => (one.id === mail.id ? { ...one, title: mail.title, waiting: mailRequests.length } : one)),
  requests: [...mailRequests, van],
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
