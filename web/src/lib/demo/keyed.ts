/** The services read by their key, imitated: the key typed says how the demo answers. */

import type { KeyedRead, Question, ReadyService, TriedRead } from '../protocol'

const reads = (...list: [name: string, path: string][]): KeyedRead[] => list.map(([name, path]) => ({ name, path, brings: name }))

const READY: ReadyService[] = [
  {
    key: 'hostinger',
    name: 'Hostinger',
    address: 'https://developers.hostinger.com',
    keysAt: 'https://hpanel.hostinger.com/profile/api',
    reads: reads(['subscriptions', '/subscriptions'], ['domains', '/domains'], ['payment_methods', '/payment-methods'], ['servers', '/servers']),
  },
  { key: 'cloudflare', name: 'Cloudflare', address: 'https://api.cloudflare.com/client/v4', reads: reads(['sites', '/zones']) },
  { key: 'digitalocean', name: 'DigitalOcean', address: 'https://api.digitalocean.com', reads: reads(['balance', '/balance']) },
  {
    key: 'asaas',
    name: 'Asaas',
    address: 'https://api.asaas.com',
    header: 'access_token',
    keysAt: 'https://www.asaas.com/customerApiAccessToken/index',
    reads: reads(['balance', '/balance'], ['due_until', '/payments?until={until}']),
  },
]

/** Keys that make the demo answer badly. */
const REFUSED_KEY = 'chave-errada'
const PART_KEY = 'chave-parcial'
const SILENT_KEY = 'chave-fora'
const SLOW_KEY = 'chave-lenta'
/** Taken when tried, and refused by the time it is kept, so that its row says so. */
export const ENDING_KEY = 'chave-vence'
const SLOW_MS = 1500

function tried({ key, byKey }: Extract<Question, { type: 'testConnector' }>): TriedRead[] {
  const open = byKey.reads.filter((read) => !read.path.includes('{'))
  if (key === REFUSED_KEY || key === SILENT_KEY) {
    return open.slice(0, 1).map(({ name }) => ({ name, problem: key === REFUSED_KEY ? 'refused' : 'offline' }))
  }
  return open.map(({ name }, at) => (key === PART_KEY && at === open.length - 1 ? { name, problem: 'forbidden' } : { name }))
}

export function askKeyed(question: Extract<Question, { type: 'testConnector' | 'readyServices' }>): ReadyService[] | TriedRead[] | Promise<TriedRead[]> {
  if (question.type === 'readyServices') return READY
  if (question.key !== SLOW_KEY) return tried(question)
  return new Promise((resolve) => setTimeout(() => resolve(tried(question)), SLOW_MS))
}
