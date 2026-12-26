/** What is in the made-up bin, as the drawing shows it. */
import type { BinEntry, BinQuestion } from '../protocol'
import { DAY } from './data'

export class DemoBin {
  #entries: BinEntry[] = [
    { id: 'festa', kind: 'conversation', subject: 'festa', name: 'Festa da escola', at: Date.now() - DAY },
    { id: 'orcamento', kind: 'file', subject: 'orcamento', name: 'Orçamento da festa.pdf', sort: 'pdf', at: Date.now() - 18 * DAY },
    { id: 'viagem', kind: 'folder', subject: 'viagem', name: 'Viagem', at: Date.now() - 27 * DAY },
  ]

  answer(question: BinQuestion): unknown {
    switch (question.type) {
      case 'bin':
        return this.#entries
      case 'binEmpty':
        this.#entries = []
        return this.#entries
      case 'binErase':
        this.#entries = this.#entries.filter((one) => one.id !== question.id)
        return this.#entries
      case 'binBack': {
        const found = this.#entries.find((one) => one.id === question.id || one.subject === question.id)
        this.#entries = this.#entries.filter((one) => one !== found)
        return { kind: found?.kind ?? 'conversation', subject: found?.subject ?? question.id, missing: [] }
      }
    }
  }
}
