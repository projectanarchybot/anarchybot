/** What waits, what is kept for later and what is kept as favourite, and the scene of their drawings. */
import {
  Refusal,
  type Agent,
  type Conversation,
  type ConversationQuestion,
  type Message,
  type ServerEvent,
  type Workspace,
} from '../protocol'
import { at, bot, DAY, models, workspace } from './data'

const rui = bot('rui', 'Rui', 'Planeja as viagens', 'arch', 'green')
const tobias = bot('tobias', 'Tobias', 'Contas e gastos', 'clover', 'blue')
const dora = bot('dora', 'Dora', 'Cuida das encomendas', 'shield', 'pink')
const nina = bot('nina', 'Nina', 'Agenda e lembretes', 'leaf', 'orange')
const agents: Agent[] = [rui, tobias, dora, nina]

const said = (id: string, when: number, text: string, agentId?: string, more: Partial<Message> = {}): Message => ({ id, at: when, text, agentId, ...more })

const of = (id: string, title: string, agentIds: string[], messages: Message[], more: Partial<Conversation> = {}): Conversation => ({
  id,
  title,
  agentIds,
  messages,
  hasOlder: false,
  activities: [],
  ...more,
})

const tomorrowAt = (hour: number) => at(hour, 0) + DAY

const conversations: Conversation[] = [
  of('encomenda', 'Encomenda', ['dora'], [
    said('e1', at(9, 5), 'avise quando a encomenda chegar'),
    said('e2', at(9, 6), 'Pode deixar, aviso assim que chegar.', 'dora'),
    said('e3', at(14, 32), 'chegou a encomenda?'),
    said('e4', at(14, 33), 'Chegou agora. Está na portaria.', 'dora'),
  ]),
  of('revisao', 'Revisão do carro', ['tobias'], [
    said('r1', at(10, 0), 'Qual o orçamento da revisão?'),
    said('r2', at(10, 1), 'O orçamento ficou em R$ 640. Deixei a mensagem para a oficina pronta.', 'tobias', {
      card: { ready: { title: 'Para a oficina', text: 'Boa tarde! Pode ser na sexta, às 9:00? Levo o carro e espero aí. Obrigada, Marina' } },
    }),
  ], { favourites: ['r2'] }),
  of('viagem', 'Viagem para Recife', ['rui', 'tobias'], [
    said('v1', at(11, 0), '@Rui, como a gente vai para Recife?'),
    said('v2', at(11, 2), 'Dá para ir de van e voltar de ônibus. Fica R$ 180 mais barato.', 'rui', { card: { proposal: true } }),
  ]),
  of('contas', 'Contas de dezembro', ['tobias'], [
    said('c1', at(12, 0), 'Fecha as contas de dezembro'),
    said('c2', at(12, 4), 'Fechei dezembro. Posso seguir com:', 'tobias', {
      card: { steps: ['Avisar quem ainda deve', 'Separar as contas de janeiro', 'Baixar os recibos'] },
    }),
  ]),
  of('casa', 'Casa', ['dora', 'nina'], [said('h1', at(8, 0), 'Bom dia, pessoal'), said('h2', at(8, 1), 'Bom dia!', 'dora')]),
  of(
    'pedidos',
    'Pedidos',
    ['nina'],
    [
      said('p1', at(13, 0), 'Monta a lista da festa da Bia'),
      said('p2', at(13, 1), 'Montando a lista, já mostro.', 'nina', { open: true }),
      said('p3', at(13, 2), 'Ver o preço da van'),
      said('p4', at(13, 3), 'Mandar a lista para a Bia'),
      said('p5', at(13, 4), 'Marcar o dentista'),
    ],
    {
      activities: [{ agentId: 'nina', state: 'working', since: Date.now() - 46_000 }],
      waiting: ['p3', 'p4', 'p5'],
      scheduled: [{ id: 'a1', conversationId: 'pedidos', text: 'lembra a Bia de levar o exame', at: tomorrowAt(8), failed: false }],
    },
  ),
]

export const moreConversations = conversations

export const moreWorkspace: Workspace = {
  ...workspace,
  models,
  agents,
  requests: [],
  live: [],
  conversations: conversations.map(({ id, title, agentIds, messages }) => ({ id, title, agentIds, latest: messages.at(-1)!.text })),
}

export class DemoMore {
  #conversations: Map<string, Conversation>

  constructor(conversations: Map<string, Conversation>) {
    this.#conversations = conversations
  }

  ask(question: ConversationQuestion): ServerEvent[] {
    const conversation = this.#conversations.get(question.conversationId)
    if (!conversation) throw new Refusal('invalid')
    const { id: conversationId } = conversation
    const keep = (changed: Partial<Conversation>) => this.#conversations.set(conversationId, { ...conversation, ...changed })
    const scheduled = conversation.scheduled ?? []
    const later = (next: typeof scheduled): ServerEvent[] => {
      keep({ scheduled: next.sort((a, b) => a.at - b.at) })
      return [{ type: 'scheduled', conversationId, scheduled: next }]
    }
    switch (question.type) {
      case 'favourite': {
        const others = (conversation.favourites ?? []).filter((id) => id !== question.messageId)
        const messageIds = question.on ? [question.messageId, ...others] : others
        keep({ favourites: messageIds })
        return [{ type: 'favourites', conversationId, messageIds }]
      }
      case 'queue':
        return this.#queue(conversation, question.change)
      case 'schedule':
        return later([...scheduled, { id: question.message.id, conversationId, text: question.message.text, at: question.at, failed: false }])
      case 'reschedule':
        return later(scheduled.map((one) => (one.id === question.messageId ? { ...one, text: question.text, at: question.at, failed: false } : one)))
      case 'unschedule':
        return later(scheduled.filter((one) => one.id !== question.messageId))
      case 'sendOn':
        return this.#sendOn(conversation, question.messageId, question.targets)
    }
  }

  #queue(conversation: Conversation, change: Extract<ConversationQuestion, { type: 'queue' }>['change']): ServerEvent[] {
    const { id: conversationId, activities } = conversation
    let { messages, waiting = [] } = conversation
    const events: ServerEvent[] = []
    if (change.kind === 'order') waiting = change.ids
    else if (change.kind === 'text') {
      messages = messages.map((one) => (one.id === change.id ? { ...one, text: change.text } : one))
      events.push({ type: 'reworded', conversationId, messageId: change.id, text: change.text })
    } else {
      messages = messages.filter((one) => one.id !== change.id)
      waiting = waiting.filter((id) => id !== change.id)
      events.push({ type: 'gone', conversationId, messageId: change.id })
    }
    this.#conversations.set(conversationId, { ...conversation, messages, waiting })
    return [...events, { type: 'activities', conversationId, activities, waiting }]
  }

  #sendOn(
    conversation: Conversation,
    messageId: string,
    targets: Extract<ConversationQuestion, { type: 'sendOn' }>['targets'],
  ): ServerEvent[] {
    const sent = conversation.messages.find((one) => one.id === messageId)
    const writer = agents.find((one) => one.id === sent?.agentId)
    if (!sent || !writer) throw new Refusal('invalid')
    return targets.map((target) => {
      const message = said(target.messageId, Date.now(), sent.text, undefined, { origin: { bot: writer.name, title: conversation.title } })
      const to = this.#conversations.get(target.conversationId)
      if (to) this.#conversations.set(to.id, { ...to, messages: [...to.messages, message] })
      return { type: 'message', conversationId: target.conversationId, message }
    })
  }
}
