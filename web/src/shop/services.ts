/**
 * The services of the store, out of the table the server reads, and how each stands for the person.
 */
import { tongueOf } from '../lib/tongue'
import table from '../../../crates/core/src/services.json' with { type: 'json' }
import { plain } from '../lib/mention'
import type { Connector, ListedService, Settings } from '../lib/protocol'
import { t } from '../lib/texts'
import { s, said } from './words'

export const SUBJECTS = ['tasks', 'money', 'design', 'meetings', 'files', 'home', 'work', 'data', 'sites'] as const
export type Subject = (typeof SUBJECTS)[number]

export type Service = Omit<ListedService, 'subject'> & { subject: Subject }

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

let listedFrom: Settings['store']
let inUse = SERVICES

/** The table of the program with what a list of the releases changed in it and added to it. */
export function servicesOf(store: Settings['store']): Service[] {
  if (store === listedFrom) return inUse
  const told = new Map((store?.services as Service[] | undefined)?.map((one) => [one.key, one]))
  const kept = SERVICES.map((one) => told.get(one.key) ?? one)
  const added = [...told.values()].filter((one) => !SERVICES.some((own) => own.key === one.key))
  listedFrom = store
  inUse = [...kept, ...added]
  return inUse
}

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

/** Addresses of this computer that are of the store: what is added with one is of its service. */
const OF_THIS_COMPUTER = new Set(SERVICES.filter((one) => one.enters === 'local').map((one) => one.address))

/** Those the person added by hand, which are of no service of the store. */
export const ownOf = (connectors: Connector[]): Connector[] => connectors.filter((one) => one.service === undefined && !OF_THIS_COMPUTER.has(one.address))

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

/** What is said of a service: by the list that brought it, or else by the program. */
export function wordsOf(service: Service): string[] {
  const tongue = tongueOf(t.language)
  // What a list of the store brings is in Portuguese and English only: in Spanish ours come first.
  if (tongue === 'es') return said[service.key] ?? service.words!.en
  return service.words?.[tongue] ?? said[service.key]!
}

const haystacks = new WeakMap<Service, string>()

/** Whether a service is what was typed, by its name, what it is for or its subject. */
export function matches(service: Service, wanted: string): boolean {
  let text = haystacks.get(service)
  if (text === undefined) {
    text = plain([service.name, ...partsOf(service).map((part) => part.name), ...wordsOf(service).slice(0, 2), s.subjects[service.subject]].join(' '))
    haystacks.set(service, text)
  }
  return text.includes(wanted)
}

/** What it is for, in a few words. */
export const shortOf = (service: Service): string => wordsOf(service)[0]!
