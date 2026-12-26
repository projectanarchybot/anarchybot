/** What the panel knows: the server it is linked to, the tab in sight and the one a bot holds. */
import type { Activity, ExtensionBot, ExtensionSaid, ExtensionTold } from '../lib/protocol'
import { forbidden } from '../../../extension/forbidden'
import { codeOfTab, isHome, siteNow } from '../../../extension/home'
import { channel, forgetLink, keepLink, linked, serverOf, type Channel, type Linked } from '../../../extension/link'
import { answerTo, hold, release } from './tab'

const FIRST_WAIT = 1000
const LONGEST_WAIT = 10_000

type Held = { tabId: number; origin: string; bot: ExtensionBot; conversation: string }
type Notice = 'kept' | 'failed' | 'page' | 'noBot'

export class Panel {
  stage = $state<'loading' | 'unlinked' | 'linking' | 'connecting' | 'ready'>('loading')
  /** The program could not be reached, and is asked for again. */
  unreachable = $state(false)
  /** The code or the key was not taken. */
  refused = $state(false)
  server = $state('')
  bot = $state<ExtensionBot | null>(null)
  held = $state<Held>()
  activity = $state<Activity | null>(null)
  /** The bot is at work in the tab: the person using the page then stops it. */
  working = $state(false)
  notice = $state<Notice>()
  /** The tab in sight. Its `url` is said only once the person gave it. */
  tab = $state<chrome.tabs.Tab>()
  /** The site of the accounts, while the program has a service: then nothing is typed. */
  readonly site = chrome.runtime.getManifest().homepage_url
  /** Entering by the account found no server in the tab: its site lists them, or is not reached. */
  account = $state<'elsewhere' | 'offline'>()

  #channel: Channel | undefined
  #retry: ReturnType<typeof setTimeout> | undefined
  #wait = FIRST_WAIT
  #giving: { tabId: number; origin: string } | undefined

  /** What can be done with the tab in sight. */
  get reach(): 'ready' | 'forbidden' | 'notGiven' {
    const url = this.tab?.url
    if (!url) return 'notGiven'
    return forbidden(url) ? 'forbidden' : 'ready'
  }

  async start(): Promise<void> {
    this.#watch()
    await this.look()
    const link = await linked()
    if (link) this.#connect(link)
    else this.stage = 'unlinked'
  }

  async look(): Promise<void> {
    const [tab] = await chrome.tabs.query({ active: true, currentWindow: true })
    this.tab = tab
  }

  /** Enters by the account: with the server in the tab, or by way of the site. */
  async enter(): Promise<void> {
    clearTimeout(this.#retry)
    await this.look()
    if (!(await this.#enterFromTab())) await this.#openSite()
  }

  async #enterFromTab(): Promise<boolean> {
    const { id, url } = this.tab ?? {}
    if (!this.site || id === undefined || !url || !isHome(url, this.site)) return false
    // A page the browser lets nothing be put in gives no code.
    const code = await codeOfTab(id).catch((error: unknown) => void console.warn(error))
    if (!code) return false
    this.account = undefined
    this.refused = this.unreachable = false
    this.server = new URL(url).origin
    this.stage = 'linking'
    this.#open({ type: 'link', code })
    return true
  }

  async #openSite(): Promise<void> {
    const address = await siteNow(this.site!)
    if (address) {
      this.account = 'elsewhere'
      await chrome.tabs.create({ url: address })
    } else {
      this.account = 'offline'
      this.#retry = setTimeout(() => void this.#openSite(), LONGEST_WAIT)
    }
  }

  /** Links with the code the program showed. `false` when the address will not do. */
  link(address: string, code: string): boolean {
    const server = serverOf(address)
    if (!server) return false
    this.refused = this.unreachable = false
    this.server = server
    this.stage = 'linking'
    this.#open({ type: 'link', code: code.trim() })
    return true
  }

  #connect({ server, key }: Linked): void {
    this.server = server
    this.stage = 'connecting'
    this.#open({ type: 'hello', key })
  }

  #open(first: ExtensionSaid): void {
    clearTimeout(this.#retry)
    this.#channel?.close()
    this.#channel = channel(
      this.server,
      first,
      (heard) => void this.#heard(heard),
      () => this.#lost(),
    )
  }

  #lost(): void {
    this.#channel = undefined
    this.#letGo()
    this.unreachable = true
    // A code is good once: the person asks for it again.
    if (this.stage === 'linking') {
      this.stage = 'unlinked'
      return
    }
    this.stage = 'connecting'
    this.#retry = setTimeout(async () => {
      const link = await linked()
      if (link) this.#connect(link)
    }, this.#wait)
    this.#wait = Math.min(this.#wait * 2, LONGEST_WAIT)
  }

  #say(said: ExtensionSaid): void {
    this.#channel?.say(said)
  }

  async #heard(heard: ExtensionTold): Promise<void> {
    switch (heard.type) {
      case 'linked':
        await keepLink({ server: this.server, key: heard.key })
        break
      case 'refused':
        this.#channel?.close()
        this.#channel = undefined
        this.#letGo()
        await forgetLink()
        this.stage = 'unlinked'
        this.refused = true
        break
      case 'ready':
        this.#wait = FIRST_WAIT
        this.unreachable = false
        this.bot = heard.bot
        this.stage = 'ready'
        break
      case 'given': {
        const giving = this.#giving
        if (!giving) break
        // The one given before is no longer the bot's.
        if (this.held && this.held.tabId !== giving.tabId) void release(this.held.tabId)
        this.held = { ...giving, bot: heard.bot, conversation: heard.conversation }
        this.activity = null
        this.working = true
        break
      }
      case 'doing':
        this.activity = heard.activity
        this.working = heard.activity?.state === 'working'
        break
      case 'ask': {
        const value = this.held ? await answerTo(this.held.tabId, heard.wanted) : null
        this.#say({ type: 'answer', id: heard.id, value })
        break
      }
      case 'ended':
        this.#letGo()
        break
      case 'kept':
        this.notice = 'kept'
        break
      case 'failed':
        this.notice = heard.why === 'other' ? 'failed' : heard.why
        break
    }
  }

  /** Gives the tab in sight to the bot, asking it what `text` says. */
  async give(text: string): Promise<void> {
    const { id: tabId, url } = this.tab ?? {}
    if (tabId === undefined || !url || this.reach !== 'ready') return
    this.notice = undefined
    try {
      await hold(tabId)
    } catch (error) {
      console.warn(error)
      this.notice = 'failed'
      return
    }
    this.#giving = { tabId, origin: new URL(url).origin }
    this.#say({ type: 'give', url, text })
  }

  keep(): void {
    const { url, title = '' } = this.tab ?? {}
    if (!url || this.reach !== 'ready') return
    this.notice = undefined
    this.#say({ type: 'keep', url, title })
  }

  /** Takes the tab from the bot: what is under way in it is given up. */
  take(why: 'person' | 'touched' | 'left' = 'person'): void {
    if (!this.held) return
    this.#say({ type: 'take', why })
    this.#letGo()
  }

  #letGo(): void {
    if (this.held) void release(this.held.tabId)
    this.held = undefined
    this.activity = null
    this.working = false
  }

  /** The held tab went somewhere: on the same site it stays, the script put in it again. */
  async #moved(tabId: number): Promise<void> {
    const { url, status } = await chrome.tabs.get(tabId)
    const held = this.held
    if (held?.tabId !== tabId) return
    // The address is no longer said once the tab left the site it was given at.
    if (!url || forbidden(url) || new URL(url).origin !== held.origin) this.take('left')
    else if (status === 'complete') await hold(tabId).catch((error: unknown) => console.warn(error))
  }

  #watch(): void {
    chrome.tabs.onActivated.addListener(() => void this.look())
    chrome.tabs.onUpdated.addListener((id, change) => {
      if (!change.status && !change.url) return
      if (id === this.tab?.id) void this.look()
      if (id === this.held?.tabId && change.status === 'complete') void this.#moved(id)
    })
    chrome.tabs.onRemoved.addListener((id) => {
      if (id === this.held?.tabId) this.take()
    })
    chrome.runtime.onMessage.addListener((message, sender) => {
      const { type } = message as { type?: string }
      // The icon was clicked: the tab in sight may be given now.
      // Who was sent to the site to find their server is on it by now.
      if (type === 'clicked') void this.look().then(() => this.account && this.#enterFromTab())
      // While it waits for the person, using the page is their part.
      else if (type === 'touched' && sender.id === chrome.runtime.id && sender.tab?.id === this.held?.tabId && this.working) this.take('touched')
    })
  }
}
