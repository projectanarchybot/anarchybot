import { urlOf } from '../browser/address'
import { csvRows } from '../lib/csv'
import type { Brought } from '../lib/protocol'

/** The address as the screens say it, or nothing where a password would travel unprotected. */
function hostOf(address: string): string | undefined {
  const url = urlOf(address)
  if (!url) return undefined
  const local = url.hostname === 'localhost' || url.hostname === '127.0.0.1'
  if (url.protocol !== 'https:' && !(url.protocol === 'http:' && local)) return undefined
  const host = url.host.replace(/^www\./, '')
  return local ? `${url.protocol}//${host}` : host
}

/**
 * The passwords in the file that Chrome, Edge, Firefox or Safari exports, one for each site and
 * name. Nothing where the file is none of those.
 */
export function passwordsIn(text: string): Brought[] | undefined {
  const [head, ...lines] = csvRows(text.replace(/^\uFEFF/, ''))
  const names = head?.map((name) => name.trim().toLowerCase()) ?? []
  const address = names.indexOf('url')
  const user = names.indexOf('username')
  const password = names.indexOf('password')
  if (address < 0 || user < 0 || password < 0) return undefined
  const found = new Map<string, Brought>()
  for (const line of lines) {
    const site = hostOf(line[address] ?? '')
    const secret = line[password]
    if (!site || !secret) continue
    const name = line[user] ?? ''
    found.set(`${site}\n${name}`, { site, user: name, password: secret })
  }
  return [...found.values()]
}

/** Banks are left to be chosen one by one. */
export const isBank = (site: string): boolean =>
  /banco|bank|itau|bradesco|santander|caixa\.|sicredi|sicoob|btgpactual|(^|\.)bb\.com|paypal|wise\.com/.test(site)
