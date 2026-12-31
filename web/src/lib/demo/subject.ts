/** Votes, the notes of a subject, the summary and the picture of how a page ended, and the scene that shows them. */
import { Refusal, type Card, type Conversation, type InsideQuestion, type Message, type Tally, type Workspace } from '../protocol'
import { at } from './data'
import type { Inside } from './inside'

const OUTING = 'passeio'
const said = (id: string, when: number, text: string, agentId?: string, card?: Card): Message => ({ id, at: when, text, agentId, card })

export const subjectConversations: Conversation[] = [
  {
    id: OUTING,
    title: 'Passeio de sábado',
    agentIds: ['nina', 'tobias'],
    hasOlder: false,
    activities: [],
    messages: [
      said('p1', at(9, 0), 'Que horas saímos?', undefined, { vote: 'horas' }),
      said('p2', at(9, 20), 'Pedido feito. Chega sexta de manhã.', 'nina', { page: 'owner' }),
      said('p3', at(9, 30), 'A sala, para ver onde vai o sofá.'),
    ],
    attachments: [{ id: 'sala', name: 'sala.jpg', bytes: 48_000, kind: 'image', messageId: 'p3' }],
  },
]

export const subjectWorkspace = (base: Workspace): Workspace => ({
  ...base,
  conversations: subjectConversations.map(({ id, title, agentIds, messages }) => ({ id, title, agentIds, latest: messages.at(-1)!.text, updatedAt: messages.at(-1)!.at })),
})

const drawnVote = (): Tally => ({
  id: 'horas',
  question: 'Que horas saímos?',
  choices: [
    { text: '7:00', votes: 2, mine: false, names: ['Bia', 'Carla'] },
    { text: '9:00', votes: 0, mine: false, names: [] },
  ],
  several: false,
  secret: false,
  endsAt: Date.now() + 3_600_000,
  closed: false,
})

/** A page as the browser of a bot would have left it: a title bar, lines and a button. */
function drawnPage(): string {
  const canvas = document.createElement('canvas')
  canvas.width = 480
  canvas.height = 280
  const pen = canvas.getContext('2d')!
  const bar = (color: string, x: number, y: number, width: number, height: number) => {
    pen.fillStyle = color
    pen.fillRect(x, y, width, height)
  }
  bar('#ffffff', 0, 0, 480, 280)
  bar('#e7e9ee', 0, 0, 480, 44)
  for (const [at, width] of [300, 380, 340].entries()) bar('#c9ced8', 32, 80 + at * 36, width, 14)
  bar('#0e7a4c', 32, 200, 160, 40)
  return canvas.toDataURL('image/jpeg').split(',')[1]!
}

export class DemoSubject {
  #conversations: Map<string, Conversation>
  #votes: Map<string, Tally>
  #notes = new Map<string, string>()
  #summaries = new Map<string, string>()

  constructor(conversations: Map<string, Conversation>) {
    this.#conversations = conversations
    const drawn = conversations.has(OUTING)
    this.#votes = new Map(drawn ? [['horas', drawnVote()]] : [])
    if (!drawn) return
    this.#notes.set(OUTING, 'Levar protetor e água\nSair antes das 9:00')
    this.#summaries.set(OUTING, 'O passeio é no sábado. A Bia leva o lanche.')
  }

  ask(question: Extract<InsideQuestion, { type: 'vote' | 'putVote' | 'castVote' | 'pagePicture' | 'conversationSummary' | 'putConversationSummary' | 'subjectNotes' | 'putSubjectNotes' }>): Inside {
    const { conversationId } = question
    switch (question.type) {
      case 'vote':
        return { answer: this.#vote(question.voteId) }
      case 'putVote': {
        const { id, messageId, question: asked, options, several, secret, endsAt } = question
        const choices = options.map((text) => ({ text, votes: 0, mine: false, names: [] }))
        this.#votes.set(id, { id, question: asked, choices, several, secret, endsAt, closed: false })
        const message = said(messageId, Date.now(), asked, undefined, { vote: id })
        const conversation = this.#conversations.get(conversationId)!
        this.#conversations.set(conversationId, { ...conversation, messages: [...conversation.messages, message] })
        return { events: [{ type: 'message', conversationId, message }] }
      }
      case 'castVote': {
        const vote = this.#vote(question.voteId)
        const choices = vote.choices.map((choice, at) => {
          const mine = question.choices.includes(at)
          return { ...choice, mine, votes: choice.votes + Number(mine) - Number(choice.mine) }
        })
        this.#votes.set(vote.id, { ...vote, choices })
        return { events: [{ type: 'voted', conversationId, voteId: vote.id }] }
      }
      case 'pagePicture':
        return { answer: drawnPage() }
      case 'conversationSummary': {
        const text = this.#summaries.get(conversationId)
        return { answer: text === undefined ? null : { text, messages: 312 } }
      }
      case 'putConversationSummary':
        this.#summaries.set(conversationId, question.text)
        return {}
      case 'subjectNotes':
        return { answer: this.#notes.get(conversationId) ?? '' }
      case 'putSubjectNotes':
        this.#notes.set(conversationId, question.text)
        return {}
    }
  }

  #vote(id: string): Tally {
    const vote = this.#votes.get(id)
    if (!vote) throw new Refusal('invalid')
    return vote
  }
}
