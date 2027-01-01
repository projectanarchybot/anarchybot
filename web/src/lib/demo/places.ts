/** Where the made-up computer is reached from, as the server would tell it. */
import { Refusal, type Arrival, type Places, type PlacesQuestion, type ReplyTo, type Session, type Workspace } from '../protocol'

/**
 * `failing`: an address of its own with something wrong. The others are of a program with a
 * service of accounts: `account` before joining it, `away` the same seen from another device,
 * `unreached` the same without internet, `linked` in one,
 * `several` in one whose service says which other servers it has, `remote` the same seen from another
 * device, `offline` with the line down, `arrival` with someone at the door, `entered` with someone
 * who just got in, `pretender` with a certificate of the name it did not ask for, and `unchecked`
 * with the public records unread for days, and `lending` one whose account has another computer,
 * and `unsure` taking nobody by what was said in the e-mail.
 */
export const PLACES_STARTS = ['failing', 'account', 'away', 'unreached', 'linked', 'several', 'remote', 'offline', 'arrival', 'entered', 'pretender', 'unchecked', 'lending', 'unsure'] as const
export type PlacesStart = (typeof PLACES_STARTS)[number]

/** The code of the window of the made-up program. */
export const WINDOW_CODE = '482917'
const SITE = 'https://exemplo.com/'
const ADDRESS = 'casa-marina.exemplo.com'
/** What the page carries to the site: the mark of the made-up computer, a challenge and where to come back. */
const ASKED = 'Zmh6rfhivXdsj8GL.Zf3kq9Lm.localhost:4317'

const account = { preparing: false, site: SITE }
const linked = { ...account, name: ADDRESS, account: 'ma…a@exemplo.com' }

const lending = { on: false, used: [], bytes: 0, limit: 20_000_000_000 }
/** What was used of this computer, once it lends. */
const used = [{ name: 'Servidor', bytes: 318_000_000, lastAt: Date.now() }]

const starts: Record<PlacesStart, Partial<Places>> = {
  failing: { own: 'time.exemplo.com', certificate: { days: 6, problem: 'port' } },
  account: { account },
  away: { account, needsCode: true },
  unreached: { account: { preparing: false } },
  linked: { account: linked },
  several: { account: linked },
  remote: { account: linked, needsCode: true },
  offline: { account: { ...linked, trouble: 'offline' } },
  arrival: { account: linked },
  entered: { account: linked },
  pretender: { account: { ...linked, strange: true } },
  unchecked: { account: { ...linked, unchecked: true } },
  lending: { account: { ...linked, lending, computers: [{ key: 'casa', name: 'Casa' }] } },
  unsure: { account: { ...linked, sure: false } },
}

export class DemoPlaces {
  #places: Places
  #arrivals: Arrival[]
  #rev = 0
  #start?: PlacesStart

  constructor(start?: PlacesStart) {
    this.#start = start
    this.#arrivals = start === 'arrival' ? [{ id: 'celular', device: 'Chrome · Android', near: 'Fortaleza', at: Date.now() }] : []
    this.#places = { local: 'localhost:4317', needsCode: false, ...(start && starts[start]) }
  }

  /** What the screen of the owner is told as it happens. */
  get anywhere(): Workspace['anywhere'] {
    const { account: now } = this.#places
    const gotIn = this.#start === 'entered' ? { device: 'Chrome · Android', at: 1 } : undefined
    return now && { rev: this.#rev, joined: now.name !== undefined, arrivals: this.#arrivals, gotIn }
  }

  /** Who came in through the account, beside the computer itself. */
  get sessions(): Session[] {
    if (!this.#places.account?.name) return []
    return [
      { id: 'android', name: 'Chrome · Android', at: Date.now(), anywhere: true },
      { id: 'windows', name: 'Chrome · Windows', at: Date.now() - 86_400_000, anywhere: true },
    ]
  }

  ask(question: PlacesQuestion): ReplyTo<PlacesQuestion['type']> {
    const pairCode = '482913'
    // The extension is in a browser of this computer, where the program is.
    if (question.type === 'linkExtension') return { code: pairCode, seconds: 300, url: `http://${this.#places.local}` }
    if (question.type === 'confirmPerson') return `${SITE}confirm#${ASKED}`
    if (question.type === 'joinAccount') {
      this.#prove(question.code)
      const offline = this.#start === 'unreached'
      this.#places = { ...this.#places, account: offline ? { preparing: false, trouble: 'offline' } : { ...account, joining: { url: `${SITE}join#${ASKED}` } } }
      this.#rev++
    } else if (question.type === 'cancelJoin') this.#places = { ...this.#places, account: this.#start === 'unreached' ? { preparing: false } : account }
    else if (question.type === 'joinedAccount') {
      this.#places = { ...this.#places, account: linked }
      this.#rev++
    } else if (question.type === 'leaveAccount') {
      this.#prove(question.code)
      this.#places = { ...this.#places, account }
      this.#rev++
    } else if (question.type === 'setLending') {
      const now = question.on ? { ...lending, on: true, used, bytes: used[0]!.bytes } : lending
      this.#places = { ...this.#places, account: { ...this.#places.account!, lending: now } }
      this.#rev++
    } else if (question.type === 'setAccountSure') {
      this.#prove(question.code)
      this.#places = { ...this.#places, account: { ...this.#places.account!, sure: question.on } }
    } else if (question.type === 'answerArrival') this.#arrivals = this.#arrivals.filter((one) => one.id !== question.id)
    return this.#places
  }

  #prove(code?: string): void {
    // What the site confirms has a dot, which no code of the window has.
    if (this.#places.needsCode && code !== WINDOW_CODE && !code?.includes('.')) throw new Refusal('wrongCode')
  }
}
