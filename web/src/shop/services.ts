/**
 * The services of the store, out of the table the server reads, and how each stands for the person.
 */
import table from '../../../crates/core/src/services.json' with { type: 'json' }
import { plain } from '../lib/mention'
import type { Connector, Registrable, Settings } from '../lib/protocol'
import { s, said } from './words'

export const SUBJECTS = ['tasks', 'money', 'design', 'meetings', 'files', 'home', 'work', 'data', 'sites'] as const
export type Subject = (typeof SUBJECTS)[number]

export type Service = {
  key: string
  name: string
  address: string
  /**
   * By its page in the browser, without entering anywhere, or by a key that is typed. Or: by its
   * parts, one by one (`parts`); by an app of ours (`app`); by a bot people talk to (`chat`); or by
   * the password vault its program reads (`vault`).
   */
  enters: 'browser' | 'open' | 'key' | 'parts' | 'app' | 'chat' | 'vault'
  /** What is typed once before anyone uses it. */
  registration?: Registrable
  /** The service this one is a part of, which is the only one listed. */
  part?: string
  /** What the bots read and write through it passes through its company. */
  middle?: boolean
  subject: Subject
  site: string
  privacy?: string
  money?: boolean
  brazil?: boolean
  /** Only for who makes programs. */
  dev?: boolean
}

/** Read by its key, as the server offers it ready: nothing of it goes in the table of what is entered. */
const ASAAS: Service = {
  key: 'asaas',
  name: 'Asaas',
  address: 'https://api.asaas.com',
  enters: 'key',
  subject: 'money',
  site: 'https://www.asaas.com',
  brazil: true,
  money: true,
}

const listed = table.services as Service[]
const beside = listed.findIndex((one) => one.key === 'mercado-pago') + 1
export const SERVICES: Service[] = [...listed.slice(0, beside), ASAAS, ...listed.slice(beside)]

export const partsOf = (service: Service): Service[] => SERVICES.filter((one) => one.part === service.key)

/** Whether a connector is of a service: by the key it was linked with, or by where it is. */
function isOf(connector: Connector, service: Service): boolean {
  if (service.enters === 'key') return connector.byKey !== undefined && connector.address === service.address
  return connector.service === service.key || (connector.service === undefined && !connector.byKey && connector.address === service.address)
}

/** The account of a service the person uses: their own before the house's. */
export function linkOf(service: Service, connectors: Connector[]): Connector | undefined {
  const linked = connectors.filter((one) => isOf(one, service))
  return linked.find((one) => one.mine) ?? linked[0]
}

/** Those the person added by hand, which are of no service of the store. */
export const ownOf = (connectors: Connector[]): Connector[] => connectors.filter((one) => one.service === undefined)

/** How a service stands: linked, waiting for the person to enter, or not linked. */
export type Standing = 'off' | 'linked' | 'unfinished' | 'ended' | 'wrong'

export function standingOf(connector: Connector | undefined): Standing {
  if (!connector) return 'off'
  if (connector.error === 'signIn') return 'unfinished'
  if (connector.error === 'signInAgain') return 'ended'
  return connector.error ? 'wrong' : 'linked'
}

/** The same, by its connector or by what else linking it leaves. */
export function standingIn(service: Service, settings: Settings | undefined): Standing {
  if (!settings) return 'off'
  const { connectors, google, notices, registrations } = settings
  switch (service.enters) {
    case 'vault':
      return registrations.some((one) => one.provider === service.registration) ? 'linked' : 'off'
    case 'chat':
      if (!notices.discordBot) return 'off'
      return notices.discordBot.error ? 'wrong' : 'linked'
    case 'app':
      return google[service.key === 'google-gmail' ? 'mail' : 'calendar'].some((one) => one.signedIn) ? 'linked' : 'off'
    case 'parts':
      return google.account || partsOf(service).some((part) => standingOf(linkOf(part, connectors)) === 'linked') ? 'linked' : 'off'
    default:
      return standingOf(linkOf(service, connectors))
  }
}

let haystacks: Map<Service, string> | undefined

/** Whether a service is what was typed, by its name, what it is for or its subject. */
export function matches(service: Service, wanted: string): boolean {
  haystacks ??= new Map(
    SERVICES.map((one) => [one, plain([one.name, ...partsOf(one).map((part) => part.name), ...(said[one.key] ?? []).slice(0, 2), s.subjects[one.subject]].join(' '))]),
  )
  return haystacks.get(service)!.includes(wanted)
}

/** What it is for, in a few words. */
export const shortOf = (service: Service): string => said[service.key]![0]!
