/** Entering by the account: the page of the person's own server, in the tab they are on, gives the code. */
import { EXTENSION_ANSWERS, EXTENSION_ASKS } from '../web/src/lib/protocol'

/** How long the page has to answer, and each port of the site. */
const ANSWERS_WITHIN = 5000
const LOOPBACK = ['localhost', '127.0.0.1', '[::1]']

/** A page of this computer, or of a name under the domain of the service: no other is asked. */
export function isHome(address: string, site?: string): boolean {
  const { protocol, hostname } = new URL(address)
  if (LOOPBACK.includes(hostname)) return protocol === 'http:' || protocol === 'https:'
  return site !== undefined && protocol === 'https:' && hostname.endsWith(`.${new URL(site).hostname}`)
}

/** Run in the page. It is sent as written, so it reads nothing from outside itself. */
function askPage(asks: string, answers: string, within: number): Promise<string | null> {
  return new Promise((done) => {
    const heard = (event: MessageEvent) => {
      const said = event.data as { anarchy?: string; code?: string } | null
      if (event.source !== window || said?.anarchy !== answers) return
      removeEventListener('message', heard)
      done(said.code ?? null)
    }
    addEventListener('message', heard)
    postMessage({ anarchy: asks }, location.origin)
    setTimeout(() => done(null), within)
  })
}

/** The code of the server in the tab, or nothing when it is not one, or the person is not in it. */
export async function codeOfTab(tabId: number): Promise<string | undefined> {
  const [first] = await chrome.scripting.executeScript({ target: { tabId }, func: askPage, args: [EXTENSION_ASKS, EXTENSION_ANSWERS, ANSWERS_WITHIN] })
  return first?.result ?? undefined
}

/** The site of the accounts, at whichever of its two ports answers. Nothing without internet. */
export async function siteNow(site: string): Promise<string | undefined> {
  const other = new URL(site)
  other.port = '4443'
  for (const address of [site, other.href]) {
    const reached = await fetch(address, { mode: 'no-cors', signal: AbortSignal.timeout(ANSWERS_WITHIN) }).then(
      () => true,
      () => false,
    )
    if (reached) return address
  }
  return undefined
}
