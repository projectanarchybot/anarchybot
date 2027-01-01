/** The services of the program and how the store groups them, read by the apps of a telephone too. */
import table from '../../../crates/core/src/services.json' with { type: 'json' }
import type { ListedService } from '../lib/protocol'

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

/** The services shown on the front of the store, beside those of Brazil. */
export const FRONT = ['notion', 'canva', 'todoist', 'dropbox', 'trello', 'figma']
