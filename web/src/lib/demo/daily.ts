/** The simple screens of the approved drawings: one assistant and one person's day. */
import type { Agent, Conversation, ConversationSummary, Mode, NewAssistant, Persona, Request, Routine, Workspace } from '../protocol'
import { at, DAY } from './data'

export const lia: Agent = { id: 'lia', name: 'Lia', role: '', engine: 'claude', model: 'opus', shape: 'bowl', color: 'violet' }

export const persona: Persona = {
  callsMe: 'Marina',
  manner: 'close',
  length: 'medium',
  remember: 'Não marque nada antes das 10:00. Meu filho tem alergia a amendoim.',
  subjects: ['agenda', 'money', 'home'],
}

export const modeOf = (assistantId: string, { callsMe, subjects }: Persona): Mode[] => [
  { personId: 'owner', advanced: false, assistantId, callsMe, subjects },
]

const talk = (id: string, title: string, latest: string, updatedAt: number, waiting = 0): ConversationSummary => ({
  id,
  title,
  agentIds: [lia.id],
  latest,
  waiting,
  updatedAt,
})

export const dailyConversations: Conversation[] = [
  {
    id: 'dentista',
    title: 'Consulta do dentista',
    agentIds: [lia.id],
    hasOlder: false,
    messages: [
      { id: 'dentista-1', at: at(9, 0), text: 'Me lembra de ligar para o dentista amanhã cedo?' },
      { id: 'dentista-2', agentId: lia.id, at: at(9, 1), text: 'Lembro sim. Te aviso às 9:00, quando o consultório abre.' },
    ],
    activities: [],
  },
]

const request: Request = {
  conversationId: 'escola',
  projectId: 'casa',
  title: 'E-mail para a escola',
  messageId: 'escola-2',
  agentId: lia.id,
  at: at(10, 20),
  approval: {
    id: 'escola-envio',
    kind: 'web',
    target: 'E-mail para secretaria@escola.example',
    reason: 'Escrevi a resposta sobre a reunião de pais. Posso enviar?',
    expiresAt: Date.now() + 40 * 60_000,
  },
}

export const dailyWorkspace = (models: Workspace['models']): Workspace => ({
  project: { id: 'casa', name: 'assistant', path: '~/assistant' },
  projects: [],
  models,
  agents: [lia],
  modes: modeOf(lia.id, persona),
  conversations: [
    talk('viagem', 'Viagem de janeiro', 'Lia está vendo os voos', at(11, 0)),
    talk('escola', request.title, 'Lia espera você', at(10, 20), 1),
    talk('dentista', 'Consulta do dentista', 'Lia: Lembro sim.', at(9, 1)),
  ],
  requests: [request],
  live: [
    {
      conversationId: 'viagem',
      activity: { agentId: lia.id, state: 'working', since: Date.now() - 46_000, step: { kind: 'web', target: 'voos para Recife' } },
    },
  ],
})

const routine = (id: string, name: string, hour: number, more: Partial<Routine>): Routine => ({
  id,
  name,
  agentId: lia.id,
  task: name,
  on: true,
  when: { kind: 'clock', days: [0, 1, 2, 3, 4, 5, 6], at: `${String(hour).padStart(2, '0')}:00` },
  zone: 'America/Sao_Paulo',
  where: 'same',
  projectId: 'casa',
  runs: [],
  ...more,
})

export const dailyRoutines: Routine[] = [
  routine('manha', 'Resumo da manhã', 8, {
    next: at(8, 0) + DAY,
    runs: [{ at: at(8, 0), status: 'done', conversationId: 'manha', messageId: 'manha-1' }],
  }),
  // Late enough to still be to come whenever the screen is looked at.
  routine('remedio', 'Lembrar do remédio', 23, { next: at(23, 59) }),
]

/** What a new assistant is, and the conversation where it greets. */
export function started({ agentId, name, shape, color, conversationId, messageId, greeting }: NewAssistant): {
  assistant: Agent
  conversation: Conversation
} {
  const assistant: Agent = { id: agentId, name, role: '', engine: 'claude', model: 'opus', shape, color }
  const message = { id: messageId, agentId, at: Date.now(), text: greeting }
  return {
    assistant,
    conversation: { id: conversationId, title: greeting, agentIds: [agentId], hasOlder: false, messages: [message], activities: [] },
  }
}
