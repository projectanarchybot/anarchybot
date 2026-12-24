import { Refusal, type KeptServer, type Question } from '../protocol'

type Asked = Extract<Question, { type: 'keptServers' | 'keepServer' | 'forgetServer' }>

/** A name of the house, or an address of its network: the only ones taken without encryption. */
const OF_THE_HOUSE = /^(localhost|127\.|10\.|192\.168\.|[^./:]+(\.local)?(:\d+)?$)/

/** The other servers kept, by the rule of the real one for their addresses. */
export class DemoKeptServers {
  #kept: KeptServer[] = []
  #ids = 0

  respond(question: Asked): KeptServer[] | undefined {
    switch (question.type) {
      case 'keptServers':
        return this.#kept
      case 'keepServer': {
        const written = question.address.trim().replace(/\/+$/, '').toLowerCase()
        const [scheme, place] = written.includes('://') ? written.split('://') : [OF_THE_HOUSE.test(written) ? 'http' : 'https', written]
        if (!place || /[/?#@\s]/.test(place) || !(scheme === 'https' || (scheme === 'http' && OF_THE_HOUSE.test(place)))) {
          throw new Refusal('invalid')
        }
        const kept = { id: question.id ?? `server-${++this.#ids}`, name: question.name, address: `${scheme}://${place}` }
        this.#kept = question.id ? this.#kept.map((one) => (one.id === question.id ? kept : one)) : [...this.#kept, kept]
        return
      }
      case 'forgetServer':
        this.#kept = this.#kept.filter((one) => one.id !== question.id)
    }
  }
}
