/** Where the made-up computer is reached from, as the server would tell it. */
import { Refusal, type Places, type PlacesQuestion, type ReplyTo } from '../protocol'

/**
 * `on`: the private network and an address of its own. `failing`: both, and each with something
 * wrong. `missing`: a computer without the program of the private network.
 */
export type PlacesStart = 'on' | 'failing' | 'missing'

const NAME = 'casa.rede-exemplo.ts.net'
const HOUSE = '192.168.0.10:4317'
/** The code of the window of the made-up program. */
export const WINDOW_CODE = '482917'

const starts: Record<PlacesStart, Partial<Places>> = {
  on: { private: { on: true, name: NAME }, own: 'time.exemplo.com' },
  failing: { private: { on: true, trouble: 'signedOut' }, own: 'time.exemplo.com', certificate: { days: 6, problem: 'port' } },
  missing: { private: { on: false, trouble: 'missing' } },
}

export class DemoPlaces {
  #places: Places

  constructor(start?: PlacesStart) {
    this.#places = { local: 'localhost:4317', private: { on: false, name: NAME }, network: { on: false, address: HOUSE }, needsCode: false, ...(start && starts[start]) }
  }

  ask(question: PlacesQuestion, pairCode = '482913'): ReplyTo<PlacesQuestion['type']> {
    // The extension is in a browser of this computer, where the program is.
    if (question.type === 'linkExtension') return { code: pairCode, seconds: 300, url: `http://${this.#places.local}` }
    if (question.type === 'pair') {
      const { private: network, own, network: house } = this.#places
      const name = own ?? (network.on ? network.name : undefined)
      const address = name ? `https://${name}` : house?.on && `http://${house.address}`
      return { code: pairCode, seconds: 300, ...(address && { url: `${address}/enter?pair=3f2a9c1d7b6e4a50918273645546372a` }) }
    }
    if (question.type === 'setPrivate' || question.type === 'setNetwork') {
      if (question.on && question.code !== WINDOW_CODE) throw new Refusal('wrongCode')
      const turned = question.type === 'setPrivate' ? { private: { on: question.on, name: NAME } } : { network: { on: question.on, address: HOUSE } }
      this.#places = { ...this.#places, ...turned }
    }
    return this.#places
  }
}
