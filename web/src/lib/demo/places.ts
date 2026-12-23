/** Where the made-up computer is reached from, as the server would tell it. */
import { Refusal, type Places, type PlacesQuestion, type ReplyTo } from '../protocol'

/**
 * `on`: the private network and an address of its own. `failing`: both, and each with something
 * wrong. `missing`: a computer without the program of the private network.
 */
export type PlacesStart = 'on' | 'failing' | 'missing'

const NAME = 'casa.rede-exemplo.ts.net'
/** The code of the window of the made-up program. */
const WINDOW_CODE = '482917'

const starts: Record<PlacesStart, Partial<Places>> = {
  on: { private: { on: true, name: NAME }, own: 'time.exemplo.com' },
  failing: { private: { on: true, trouble: 'signedOut' }, own: 'time.exemplo.com', certificate: { days: 6, problem: 'port' } },
  missing: { private: { on: false, trouble: 'missing' } },
}

export class DemoPlaces {
  #places: Places

  constructor(start?: PlacesStart) {
    this.#places = { local: 'localhost:4317', private: { on: false, name: NAME }, needsCode: false, ...(start && starts[start]) }
  }

  ask(question: PlacesQuestion): ReplyTo<PlacesQuestion['type']> {
    if (question.type === 'pair') {
      const address = this.#places.private.on ? this.#places.private.name : this.#places.own
      return { code: '482913', seconds: 300, ...(address && { url: `https://${address}/enter?pair=3f2a9c1d7b6e4a50918273645546372a` }) }
    }
    if (question.type === 'setPrivate') {
      if (question.on && question.code !== WINDOW_CODE) throw new Refusal('wrongCode')
      this.#places = { ...this.#places, private: { on: question.on, name: NAME } }
    }
    return this.#places
  }
}
