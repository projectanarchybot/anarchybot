/** The drawing of a bot that offers a service: what becomes of the card, and of the conversation. */
import type { Conversation, Question, ServerEvent } from '../protocol'
import { at } from './data'

const ID = 'lista'
const ANSWER = 'lista-2'

export const offeringConversation: Conversation = {
  id: ID,
  title: 'Lista da semana',
  agentIds: ['nina'],
  hasOlder: false,
  messages: [
    { id: 'lista-1', at: at(9, 20), text: 'Passa essa lista para o meu Todoist' },
    { id: ANSWER, agentId: 'nina', at: at(9, 20), text: 'A lista está pronta, com 6 tarefas. Falta ligar o seu Todoist para eu mandar.' },
  ],
  serviceOffers: [{ messageId: ANSWER, agentId: 'nina', service: 'todoist' }],
  activities: [],
}

export class DemoServiceOffer {
  readonly #conversations: Map<string, Conversation>
  readonly #emit: (event: ServerEvent) => void

  constructor(conversations: Map<string, Conversation>, emit: (event: ServerEvent) => void) {
    this.#conversations = conversations
    this.#emit = emit
  }

  answer({ link }: Extract<Question, { type: 'answerServiceOffer' }>): void {
    if (!link) this.#close()
  }

  /** The way back from the service came: the card goes and the bot takes the conversation up. */
  linked(): void {
    const conversation = this.#close()
    if (!conversation) return
    const message = { id: 'lista-3', agentId: 'nina', at: at(9, 22), text: 'Pronto: mandei as 6 tarefas para o seu Todoist.' }
    this.#conversations.set(ID, { ...conversation, messages: [...conversation.messages, message] })
    this.#emit({ type: 'message', conversationId: ID, message })
  }

  /** The conversation as it is after, when a card waited in it. */
  #close(): Conversation | undefined {
    const conversation = this.#conversations.get(ID)
    if (!conversation?.serviceOffers?.length) return
    const closed = { ...conversation, serviceOffers: [] }
    this.#conversations.set(ID, closed)
    this.#emit({ type: 'serviceOffers', conversationId: ID, personId: 'owner', offers: [] })
    return closed
  }
}
