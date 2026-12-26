import type { KeptServer, Question } from '../protocol'

type Asked = Extract<Question, { type: 'keptServers' | 'keepServer' | 'forgetServer' }>

/** The other servers kept from before the account listed them: one may be renamed or forgotten. */
export class DemoKeptServers {
  #kept: KeptServer[]

  constructor(one: boolean) {
    this.#kept = one ? [{ id: 'loja', name: 'Loja', address: 'https://loja.exemplo.com' }] : []
  }

  respond(question: Asked): KeptServer[] | undefined {
    switch (question.type) {
      case 'keptServers':
        return this.#kept
      case 'keepServer':
        this.#kept = this.#kept.map((one) => (one.id === question.id ? { ...one, name: question.name } : one))
        return
      case 'forgetServer':
        this.#kept = this.#kept.filter((one) => one.id !== question.id)
    }
  }
}
