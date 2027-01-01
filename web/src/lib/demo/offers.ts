import type { Home, Offering, Question, Quiet } from '../protocol'

/** What the main bot of the drawings offers, the app that stopped and the numbers of the week. */
export class DemoOffers {
  #offering: Offering
  #quiet: Quiet | null = null
  #shown: Pick<Home, 'help' | 'stopped' | 'week'>

  constructor(shown: boolean) {
    this.#offering = { on: shown, reach: 'normal', topics: ['deadlines', 'replies', 'next'] }
    this.#shown = shown
      ? {
          help: {
            id: 'relatorio',
            agentId: 'lia',
            title: 'Sexta você entrega o relatório',
            detail: 'Você disse isso na segunda. Preparo um rascunho com o que já está nas suas notas?',
            button: 'Preparar',
          },
          stopped: { key: 'mail:casa', app: 'mail', name: 'marina@exemplo.com', at: new Date().setHours(7, 10, 0, 0) },
          week: [
            { label: 'Treinos', done: 2, of: 3 },
            { label: 'Noites com 7 horas de sono', done: 5, of: 6 },
            { label: 'Gasto fora de casa', done: 18_000, of: 25_000, currency: 'BRL' },
          ],
        }
      : {}
  }

  home(): Pick<Home, 'help' | 'stopped' | 'week'> {
    return this.#shown
  }

  respond(question: Extract<Question, { type: 'offering' | 'answerOffer' | 'quiet' }>): Offering | Quiet | null | undefined {
    switch (question.type) {
      case 'offering':
        this.#offering = { ...this.#offering, ...question.set }
        return this.#offering
      case 'quiet':
        // No day at all is no quiet hours, as the server keeps it.
        if (question.set) this.#quiet = question.set.days.length > 0 ? question.set : null
        return this.#quiet
      case 'answerOffer': {
        const { help, stopped, week } = this.#shown
        this.#shown = { help: help?.id === question.id ? undefined : help, stopped: stopped?.key === question.id ? undefined : stopped, week }
      }
    }
  }
}
