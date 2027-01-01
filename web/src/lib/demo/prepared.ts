import type { BotTrial, BotTrials, Conversation, GroupFact, NoteChange, PreparedQuestion, Workspace } from '../protocol'
import { conversations, teamwork, workspace, yesterday } from './data'
import { asHouse } from './people'

/** A group of the house beside the talks of always. */
export const preparedConversations: Conversation[] = [...conversations, { ...teamwork, id: 'casa', title: 'Casa', group: { told: '', stopped: [] } }]

/** With the people of the house, and Tobias as who the person talks to first. */
export const preparedWorkspace: Partial<Workspace> = {
  ...asHouse,
  modes: [{ personId: 'owner', advanced: true, assistantId: 'tobias' }],
  conversations: [...workspace.conversations, { id: 'casa', title: 'Casa', agentIds: ['nina', 'ivo'], latest: '', waiting: 0 }],
}

/** Bots that prepare themselves, and memory. Without the scene nothing is offered and nothing waits. */
export class DemoPrepared {
  #shown: boolean
  #trials: BotTrial[] = []
  #cost?: number
  #offered: boolean
  #carer: string | null = null
  #changes: NoteChange[]
  #facts: GroupFact[]
  #ids = 0

  constructor(shown: boolean) {
    this.#shown = shown
    this.#offered = shown
    this.#changes = shown ? [{ id: 'change-1', before: 'Reunião da escola às 9', after: 'Reunião da escola às 10', by: 'bia' }] : []
    this.#facts = shown
      ? [
          { id: 'fact-1', text: 'A feira é no sábado de manhã' },
          { id: 'fact-2', text: 'Théo tem natação na quarta' },
        ]
      : []
  }

  #told(): BotTrials {
    return { trials: this.#trials, cost: this.#cost }
  }

  respond(question: PreparedQuestion): unknown {
    switch (question.type) {
      case 'askToPrepare':
        return [
          { question: 'De quem é a agenda?', options: ['Só minha', 'Da família'] },
          { question: 'Quando aviso?', options: ['Na véspera', 'No mesmo dia'] },
        ]
      case 'botTrials':
        return this.#told()
      case 'putBotTrials':
        this.#trials = question.trials.map((one) => ({ ...this.#trials.find((kept) => kept.ask === one.ask), ...one }))
        return this.#told()
      case 'runBotTrials':
        this.#trials = this.#trials.map((one) => ({ ...one, former: one.answer, answer: 'Às 17h, na porta da escola.' }))
        this.#cost = 0.02
        return this.#told()
      case 'studyBot':
        return { sentences: ['A escola fecha às 17h30.', 'A reunião de pais é na primeira segunda do mês.'], unread: [] }
      case 'skillUsers':
        return { everyone: false, used: [{ agentId: 'nina', uses: 12, usedAt: yesterday(18) }] }
      case 'botOffer':
        return this.#offered ? { id: 'offer-1', label: 'preço de mercado', times: 9 } : null
      case 'answerBotOffer':
        this.#offered = false
        return
      case 'botCarer':
        return this.#carer
      case 'setBotCarer':
        this.#carer = question.person ?? null
        return
      case 'noteChanges':
        return this.#changes
      case 'answerNoteChange':
        this.#changes = this.#changes.filter((one) => one.id !== question.id)
        return
      case 'groupFacts':
        return this.#shown ? this.#facts : []
      case 'putGroupFact': {
        const { id = `fact-new-${++this.#ids}`, text } = question
        this.#facts = this.#facts.some((one) => one.id === id) ? this.#facts.map((one) => (one.id === id ? { id, text } : one)) : [...this.#facts, { id, text }]
        return
      }
      case 'removeGroupFact':
        this.#facts = this.#facts.filter((one) => one.id !== question.id)
        return
      case 'shareSkill':
        return
    }
  }
}
