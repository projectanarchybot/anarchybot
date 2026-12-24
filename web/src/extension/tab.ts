/** Does in the tab the person gave what the server asks of it, through the script injected there. */
import type { FromPage, ToPage } from '../../../extension/page'
import type { LastPressed, TabDone, TabPage, TabShot, TabVideo, TabWanted } from '../lib/protocol'

/** How long a page is waited for after something was done in it. */
const SETTLES_WITHIN = 10_000
const PAUSE = 100

const sleep = (ms: number) => new Promise((done) => setTimeout(done, ms))

export const tell = (tabId: number, message: ToPage): Promise<FromPage> => chrome.tabs.sendMessage(tabId, message) as Promise<FromPage>

/** Puts the script in the page, once, and has it watch for the person. Only the tab that was given lets this be done. */
export async function hold(tabId: number): Promise<void> {
  await chrome.scripting.executeScript({ target: { tabId }, files: ['page.js'] })
  await tell(tabId, { kind: 'hold' })
}

/** A page no longer there has nothing to let go of. */
export const release = (tabId: number): Promise<unknown> => tell(tabId, { kind: 'release' }).catch(() => undefined)

async function settled(tabId: number): Promise<void> {
  const until = Date.now() + SETTLES_WITHIN
  // What a press does begins a moment after it.
  await sleep(PAUSE * 2)
  while (Date.now() < until && (await chrome.tabs.get(tabId)).status === 'loading') await sleep(PAUSE)
}

/** What is seen of the tab, which the browser only pictures while it is the one shown. */
async function picture(tabId: number, hide: number[]): Promise<TabShot> {
  const shown = async () => (await chrome.tabs.get(tabId)).active
  if (!(await shown())) return {}
  // A page that refuses to be prepared is not pictured.
  if (!((await tell(tabId, { kind: 'picture', hide })) as TabDone).done) return {}
  let data: string | undefined
  try {
    // Drawn again without what was hidden before it is pictured.
    await sleep(PAUSE)
    const { windowId } = await chrome.tabs.get(tabId)
    const taken = await chrome.tabs.captureVisibleTab(windowId, { format: 'jpeg', quality: 80 })
    if (await shown()) data = taken.slice(taken.indexOf(',') + 1)
  } finally {
    const { still } = (await tell(tabId, { kind: 'show' })) as { still: boolean }
    // A page that brought back what was hidden may have shown it in the picture.
    if (!still) data = undefined
  }
  return { data }
}

async function perform(tabId: number, wanted: TabWanted): Promise<TabPage | TabDone | TabShot | TabVideo | LastPressed> {
  if (wanted.kind === 'snapshot' || wanted.kind === 'last') {
    await settled(tabId)
    await hold(tabId)
    return (await tell(tabId, wanted)) as TabPage | LastPressed
  }
  await hold(tabId)
  if (wanted.kind === 'picture') return picture(tabId, wanted.hide)
  // Nothing is done to the page, so nothing is waited for.
  if (wanted.kind === 'video') return (await tell(tabId, wanted)) as TabVideo
  const done = (await tell(tabId, wanted)) as TabDone
  await settled(tabId)
  return done
}

/** The answer to what was asked. What could not be done says so, never ends the tab. */
export function answerTo(tabId: number, wanted: TabWanted): Promise<TabPage | TabDone | TabShot | TabVideo | LastPressed | null> {
  return perform(tabId, wanted).catch((error: unknown) => {
    console.warn(error)
    // A page that could not be read is told as nothing, which the server says it could not read.
    return wanted.kind === 'snapshot' ? null : { done: false as const }
  })
}
