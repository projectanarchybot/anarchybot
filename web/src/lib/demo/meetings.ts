/** The meetings as the imitated server keeps them, with what their drawings show. */
import type { Agent, Conversation, Meeting, MeetingPoint, MeetingQuestion, MeetingTopic, Message, Workspace } from '../protocol'
import { at, DAY, models } from './data'
import { dateOf } from '../page-format'
import type { CallScript } from './call'

const bot = (id: string, name: string, role: string, shape: Agent['shape'], color: Agent['color']): Agent => ({
  id,
  name,
  role,
  engine: 'claude',
  model: 'Sonnet 5.6',
  shape,
  color,
})

const meetingAgents: Agent[] = [
  bot('lia', 'Lia', 'Organização', 'petals', 'violet'),
  bot('ivo', 'Ivo', 'Vendas', 'leaf', 'green'),
  bot('dora', 'Dora', 'Estoque e compras', 'shield', 'pink'),
  bot('tobias', 'Tobias', 'Dinheiro', 'clover', 'blue'),
  bot('rui', 'Rui', 'Pesquisa', 'burst', 'yellow'),
  bot('nina', 'Nina', 'Agenda', 'arch', 'orange'),
]

const GROUP = 'loja'

export const meetingConversations: Conversation[] = [
  { id: GROUP, title: 'Equipe da loja', agentIds: meetingAgents.map((one) => one.id), hasOlder: false, messages: [], activities: [] },
]

export const meetingWorkspace: Workspace = {
  project: { id: 'casa', name: 'Casa', path: '~/casa' },
  projects: [{ id: 'casa', name: 'Casa', path: '~/casa', conversations: 1 }],
  models,
  agents: meetingAgents,
  modes: [{ personId: 'owner', advanced: false, assistantId: 'lia', callsMe: 'Marina' }],
  conversations: [{ id: GROUP, title: 'Equipe da loja', agentIds: meetingConversations[0]!.agentIds, latest: 'Equipe da loja', waiting: 0 }],
  requests: [],
  live: [],
}

/** `YYYY-MM-DD` of the next of a weekday, Monday as 1. */
function next(weekday: number): string {
  const today = ((new Date().getDay() + 6) % 7) + 1
  return dateOf(Date.now() + ((weekday - today + 7) % 7 || 7) * DAY)
}

const topic = (id: number, title: string, agentId: string | undefined, minutes: number, state: MeetingTopic['state'] = 'next', recap = false): MeetingTopic => ({
  id,
  title,
  agentId,
  minutes,
  state,
  recap,
})

const seat = (agentId: string, task?: string) => ({ agentId, ready: true, missed: false, task })

const seats = [
  seat('lia'),
  seat('ivo', 'Prepara os números da semana'),
  seat('dora', 'Confere o que está acabando'),
  seat('tobias', 'Separa o que vence'),
  seat('rui', 'Vê os preços dos fornecedores'),
]

const planned: Meeting = {
  id: 'segunda',
  conversationId: GROUP,
  title: 'Reunião de segunda',
  chair: 'lia',
  state: 'planned',
  byVoice: false,
  alone: false,
  toBoard: true,
  every: 'week',
  weekday: 1,
  at: '09:00',
  zone: 'America/Sao_Paulo',
  turns: 0,
  asking: false,
  bots: seats,
  topics: [
    topic(1, 'O que combinamos na última', 'lia', 1, 'next', true),
    topic(2, 'Vendas da semana', 'ivo', 3),
    topic(3, 'Estoque', 'dora', 3),
    topic(4, 'Contas a pagar', 'tobias', 3),
    topic(5, 'Próximos passos', undefined, 5),
  ],
  points: [],
  hands: [],
  previous: true,
  requests: 12,
}

const point = (id: string, kind: MeetingPoint['kind'], text: string, topicTitle: string, agentId?: string, due?: string, kept = true): MeetingPoint => ({
  id,
  kind,
  text,
  agentId,
  due,
  topic: topicTitle,
  kept,
  confirmed: false,
})

/** What is being said when the drawing of the meeting is taken. */
function going(meeting: Meeting): Meeting {
  return {
    ...meeting,
    state: 'going',
    topics: [
      topic(2, 'Vendas da semana', 'ivo', 2, 'done'),
      topic(3, 'Estoque', 'dora', 3, 'now'),
      topic(4, 'Contas a pagar', 'tobias', 3),
      topic(5, 'Próximos passos', undefined, 5),
    ],
    points: [point('promo', 'task', 'Promoção de quinta', 'Vendas da semana', 'ivo', next(3))],
    speaker: 'dora',
    hands: ['tobias'],
    shown: [
      {
        kind: 'numbers',
        items: [
          { label: 'Café em grão', value: '3 dias' },
          { label: 'Leite', value: '9 dias' },
          { label: 'Preço do café', value: 'R$ 62', note: '+9%', tone: 'attention' },
        ],
      },
    ],
    turns: 3,
    startedAt: at(9, 0),
  }
}

/** The call of the drawing, where Dora speaks. */
export const meetingCall: CallScript = {
  heard: 'Pode seguir.',
  sentences: ['O café acaba na quarta. O fornecedor subiu nove por cento.', 'Sugiro comprar para duas semanas, não para o mês.'],
}

const said: Message[] = [
  { id: 'dito-1', agentId: 'ivo', at: at(9, 1), text: 'As vendas subiram nesta semana. A promoção de quinta puxou o resto.' },
  { id: 'dito-2', agentId: 'dora', at: at(9, 4), text: 'O café acaba na quarta. O fornecedor subiu nove por cento. Sugiro comprar para duas semanas, não para o mês.' },
]

/** The record of the drawing. */
function ended(meeting: Meeting): Meeting {
  return {
    ...meeting,
    state: 'ended',
    speaker: undefined,
    hands: [],
    shown: undefined,
    topics: meeting.topics.map((one) => ({ ...one, state: 'done' })),
    points: [
      point('cafe', 'decided', 'Comprar café para duas semanas', 'Estoque'),
      point('pao', 'decided', 'Promoção de pão na quinta', 'Vendas da semana'),
      point('pedir', 'task', 'Pedir 12 kg de café', 'Estoque', 'dora', dateOf(Date.now())),
      point('cotar', 'task', 'Cotar outros dois fornecedores', 'Estoque', 'rui', next(3)),
      point('escrever', 'task', 'Escrever a promoção', 'Vendas da semana', 'ivo', next(3)),
      point('boleto', 'task', 'Adiar o boleto do aluguel', 'Contas a pagar', 'tobias', next(5), false),
    ],
    summary: 'Vendas subiram na semana e o café está acabando. Vocês preferiram comprar menos agora, por causa do aumento.',
    firstMessage: said[0]!.id,
    lastMessage: said.at(-1)!.id,
    endedAt: at(9, 18),
  }
}

export class DemoMeetings {
  #meeting: Meeting = planned

  /** The meetings of the group after what was asked, and what was said by it. */
  ask(question: MeetingQuestion): { meetings: Meeting[]; said?: Message[] } {
    const meeting = this.#meeting
    switch (question.type) {
      case 'meetingPlan':
        this.#meeting = meeting.state === 'ended' ? planned : meeting
        break
      case 'meetingSave': {
        const { topics, bots, ...rest } = question.edit
        this.#meeting = {
          ...meeting,
          ...rest,
          bots: bots.map((id) => seats.find((one) => one.agentId === id) ?? seat(id)),
          topics: topics.map((one, index) => topic(one.id ?? 100 + index, one.title, one.agentId, one.minutes)),
        }
        break
      }
      case 'meetingStart':
        if (meeting.state === 'going') break
        this.#meeting = going(meeting)
        return { meetings: [this.#meeting], said }
      case 'meetingPass': {
        const now = meeting.topics.findIndex((one) => one.state === 'now')
        const topics = meeting.topics.map((one, index): MeetingTopic => ({ ...one, state: index <= now ? 'done' : index === now + 1 ? 'now' : 'next' }))
        const speaker = topics.find((one) => one.state === 'now')?.agentId ?? meeting.chair
        this.#meeting = { ...meeting, topics, speaker, hands: meeting.hands.filter((id) => id !== speaker) }
        break
      }
      case 'meetingEnd':
        this.#meeting = ended(meeting)
        break
      case 'meetingKeep':
      case 'meetingConfirm':
        this.#meeting = {
          ...meeting,
          points: meeting.points.map((one) =>
            question.type === 'meetingKeep'
              ? one.id === question.point
                ? { ...one, kept: question.kept }
                : one
              : { ...one, confirmed: one.confirmed || (one.kind === 'task' && one.kept) },
          ),
        }
    }
    return { meetings: [this.#meeting] }
  }
}
