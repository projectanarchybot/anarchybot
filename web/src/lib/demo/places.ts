/** Where the made-up computer is reached from, as the server would tell it. */
import { Refusal, type Arrival, type Places, type PlacesQuestion, type ReplyTo, type Workspace } from '../protocol'

/**
 * `on`: the private network and an address of its own. `failing`: both, and each with something
 * wrong. `missing`: a computer without the program of the private network. The others are of a program
 * with a service of accounts: `account` before joining it, `away` the same seen from another device,
 * `linked` in one, `offline` with the line down, `arrival` with someone at the door, `both` in one
 * with the private network on too, `pretender` with a certificate of the name it did not ask for,
 * and `unchecked` with the public records unread for days.
 */
export const PLACES_STARTS = ['on', 'failing', 'missing', 'account', 'away', 'linked', 'offline', 'arrival', 'both', 'pretender', 'unchecked'] as const
export type PlacesStart = (typeof PLACES_STARTS)[number]

const NAME = 'casa.rede-exemplo.ts.net'
const HOUSE = '192.168.0.10:4317'
/** The code of the window of the made-up program. */
export const WINDOW_CODE = '482917'
const SITE = 'https://exemplo.com/'
const ADDRESS = 'casa-marina.exemplo.com'
const JOINING = 'KD74MQ'
/** The mark of the key of the made-up computer, which its link carries after the code. */
const MARK = 'Zmh6rfhivXdsj8GL'

const account = { preparing: false, site: SITE }
const linked = { ...account, name: ADDRESS }

const starts: Record<PlacesStart, Partial<Places>> = {
  on: { private: { on: true, name: NAME }, own: 'time.exemplo.com' },
  failing: { private: { on: true, trouble: 'signedOut' }, own: 'time.exemplo.com', certificate: { days: 6, problem: 'port' } },
  missing: { private: { on: false, trouble: 'missing' } },
  account: { account },
  away: { account, needsCode: true },
  linked: { account: linked },
  offline: { account: { ...linked, trouble: 'offline' } },
  arrival: { account: linked },
  both: { account: linked, private: { on: true, name: NAME } },
  pretender: { account: { ...linked, strange: true } },
  unchecked: { account: { ...linked, unchecked: true } },
}

export class DemoPlaces {
  #places: Places
  #arrivals: Arrival[]
  #rev = 0

  constructor(start?: PlacesStart) {
    this.#arrivals = start === 'arrival' ? [{ id: 'celular', device: 'Chrome · Android', near: 'Fortaleza', at: Date.now() }] : []
    this.#places = { local: 'localhost:4317', private: { on: false, name: NAME }, network: { on: false, address: HOUSE }, needsCode: false, ...(start && starts[start]) }
  }

  /** What the screen of the owner is told as it happens. */
  get anywhere(): Workspace['anywhere'] {
    return this.#places.account && { rev: this.#rev, arrivals: this.#arrivals }
  }

  /** The code was confirmed on the site. */
  confirm(): void {
    if (!this.#places.account?.joining) return
    this.#places = { ...this.#places, account: linked }
    this.#rev++
  }

  ask(question: PlacesQuestion): ReplyTo<PlacesQuestion['type']> {
    const pairCode = '482913'
    // The extension is in a browser of this computer, where the program is.
    if (question.type === 'linkExtension') return { code: pairCode, seconds: 300, url: `http://${this.#places.local}` }
    if (question.type === 'confirmPerson') return SITE
    if (question.type === 'pair') {
      const { private: network, own, network: house } = this.#places
      const name = own ?? this.#places.account?.name ?? (network.on ? network.name : undefined)
      const address = name ? `https://${name}` : house?.on && `http://${house.address}`
      return { code: pairCode, seconds: 300, ...(address && { url: `${address}/enter?pair=3f2a9c1d7b6e4a50918273645546372a` }) }
    }
    if (question.type === 'joinAccount') {
      this.#prove(question.code)
      this.#places = { ...this.#places, account: { ...account, joining: { code: JOINING, url: `${SITE}link#${JOINING}.${MARK}` } } }
    } else if (question.type === 'cancelJoin') this.#places = { ...this.#places, account }
    else if (question.type === 'leaveAccount') {
      this.#prove(question.code)
      this.#places = { ...this.#places, account }
    } else if (question.type === 'answerArrival') this.#arrivals = this.#arrivals.filter((one) => one.id !== question.id)
    if (question.type === 'setPrivate' || question.type === 'setNetwork') {
      if (question.on && question.code !== WINDOW_CODE) throw new Refusal('wrongCode')
      const turned = question.type === 'setPrivate' ? { private: { on: question.on, name: NAME } } : { network: { on: question.on, address: HOUSE } }
      this.#places = { ...this.#places, ...turned }
    }
    return this.#places
  }

  #prove(code?: string): void {
    if (this.#places.needsCode && code !== WINDOW_CODE) throw new Refusal('wrongCode')
  }
}
