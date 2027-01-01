/** The demonstration of who was left waiting, with the messages ready for one yes. */
import type { Conversation, Question, Request, Waiting, Workspace } from '../protocol'
import { dayConversations, dayWorkspace } from './day'
import { inMinutes } from './data'

const WAITING: Waiting[] = [
  { id: 'marina', conversationId: 'botas', who: 'Marina', way: 'mail', address: 'marina@exemplo.com', what: 'a bota preta 37', words: 'Olá, Marina. A bota preta 37 chegou. Deseja que eu separe?', until: inMinutes(60 * 24 * 20) },
  { id: 'theo', conversationId: 'botas', who: 'Théo', way: 'chat', address: '', what: 'a bota 40', words: 'Olá, Théo. A bota 40 voltou ao estoque.', until: inMinutes(60 * 24 * 6) },
]

const shown = (rows: Waiting[]): string =>
  rows.map((one) => `Para ${one.who} (${one.way === 'mail' ? one.address : 'conversa'}):\n${one.words}`).join('\n\n')

const REQUEST: Request = {
  conversationId: 'botas',
  projectId: 'casa',
  title: 'Botas que esperavam',
  messageId: 'botas-2',
  agentId: 'nina',
  at: inMinutes(-2),
  approval: { id: 'avisar', kind: 'tool', target: 'tell_waiting', command: shown(WAITING), reason: 'Chegou o estoque das botas.', eachTime: true, weight: 'alone', expiresAt: inMinutes(600) },
}

const boots: Conversation = {
  id: 'botas',
  title: 'Botas que esperavam',
  agentIds: ['nina'],
  hasOlder: false,
  messages: [
    { id: 'botas-1', at: inMinutes(-3), text: 'Chegaram as botas.' },
    { id: 'botas-2', agentId: 'nina', at: inMinutes(-2), text: 'Duas pessoas esperavam. As mensagens estão prontas.', approval: REQUEST.approval },
  ],
  activities: [],
}

export const toldConversations: Conversation[] = [boots, ...dayConversations]

export const toldWorkspace: Workspace = {
  ...dayWorkspace,
  conversations: [{ id: 'botas', title: 'Botas que esperavam', agentIds: ['nina'], latest: 'Posso enviar?', waiting: 1 }, ...dayWorkspace.conversations],
  requests: [REQUEST],
  runs: [],
  live: [],
}

export class DemoTold {
  #waiting = WAITING

  /** The list after the question, and the request as it reads after what was rewritten. */
  answer(question: Extract<Question, { type: 'whoWaits' | 'readyMessages' }>): { waiting: Waiting[]; request?: Request } {
    if (question.type === 'whoWaits') {
      this.#waiting = this.#waiting.filter((one) => one.id !== question.drop)
      return { waiting: question.agentId === REQUEST.agentId ? this.#waiting : [] }
    }
    const texts = new Map(question.texts?.map(({ id, text }) => [id, text]))
    if (texts.size === 0) return { waiting: this.#waiting }
    this.#waiting = this.#waiting.map((one) => ({ ...one, words: texts.get(one.id) ?? one.words }))
    return { waiting: this.#waiting, request: { ...REQUEST, approval: { ...REQUEST.approval, command: shown(this.#waiting) } } }
  }
}
