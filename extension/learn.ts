/**
 * Learning from what the person browses: off until they choose a site, never in a private window,
 * never a page with a password, of a bank or about health. What is learned is a list of theirs in
 * the program, where it is read and erased.
 */
import { extensionWords } from '../web/src/lib/words/pages/extension'
import { unlearnable } from './forbidden'
import { channel, linked } from './link'

export async function chosenSites(): Promise<string[]> {
  const { sites } = await chrome.storage.local.get(['sites'])
  return Array.isArray(sites) ? (sites as string[]) : []
}

/** What the browser is asked to let the extension see of a site: patterns say no port. */
const patternOf = (origin: string) => ({ origins: [`${new URL(origin).protocol}//${new URL(origin).hostname}/*`] })

/** Asked while the person presses, or the browser refuses to ask them. */
export async function chooseSite(origin: string): Promise<boolean> {
  if (!(await chrome.permissions.request(patternOf(origin)))) return false
  const sites = await chosenSites()
  await chrome.storage.local.set({ sites: [...new Set([...sites, origin])] })
  return true
}

export async function dropSite(origin: string): Promise<void> {
  const sites = (await chosenSites()).filter((one) => one !== origin)
  await chrome.storage.local.set({ sites })
  const pattern = patternOf(origin)
  if (!sites.some((one) => patternOf(one).origins[0] === pattern.origins[0])) await chrome.permissions.remove(pattern)
}

/** A page with a password is one of an account, and nothing of it is learned. */
const asksPassword = () => document.querySelector('input[type=password]') !== null

export async function learnFrom(tabId: number, address: string, title: string): Promise<void> {
  if (unlearnable(address, title) || !(await chosenSites()).includes(new URL(address).origin)) return
  const link = await linked()
  if (!link) return
  const [page] = await chrome.scripting.executeScript({ target: { tabId }, func: asksPassword })
  if (page?.result !== false) return
  const list = extensionWords(navigator.language).learnedList
  const said = channel(
    link.server,
    { type: 'hello', key: link.key },
    (heard) => {
      if (heard.type === 'ready') said.say({ type: 'learn', list, url: address, title })
      else said.close()
    },
    () => {},
  )
}
