/** The browser of one conversation as a screen shows it, whatever the screen: what it was told and
 * what the person asked of it. */
import type { App } from '../lib/app.svelte'
import { connectBrowser } from '../lib/browserLine'
import type { BrowserCommand, BrowserLine, BrowserState, BrowserTold, Taught, TaughtStep } from '../lib/protocol'
import { t } from '../lib/page-texts'

/** How long what a press did is said. */
const SAID_MS = 4000

export class BrowserSession {
  page = $state.raw<BrowserState>({
    type: 'state',
    agentId: null,
    url: '',
    title: '',
    canBack: false,
    canForward: false,
    loading: false,
    held: false,
    open: false,
    width: 1280,
    height: 800,
    mark: null,
    log: [],
    tabs: [],
    whole: false,
    replay: null,
  })
  /** Whether the socket is up. */
  there = $state(true)
  /** An address that is none. */
  wrong = $state(false)
  /** The addresses offered while one is written, asked for the first time one is. */
  visited = $state.raw<string[]>([])
  #asked = false
  text = $state<string>()
  teaching = $state.raw<{ steps: TaughtStep[]; since: number }>()
  taught = $state.raw<{ agentId: string; learned: Taught[] }>()
  /** How the last copy, paste or new tab went. */
  note = $state<string>()
  /** What was copied and could not be put on the clipboard, to be selected by hand. */
  copied = $state<string>()
  #canvas = $state<HTMLCanvasElement>()
  /** A finger moves a pointer. */
  pointing = $state(false)

  #line: BrowserLine | undefined
  #painted = Promise.resolve()
  /** The last picture, kept for a canvas that takes the place of the one it was painted on. */
  #picture: ImageBitmap | undefined

  offerVisited() {
    if (this.#asked) return
    this.#asked = true
    this.app.ask({ type: 'visitedAddresses' }).then(
      (visited) => (this.visited = visited),
      // Asked again the next time: without them the address is written as before.
      () => (this.#asked = false),
    )
  }

  constructor(private readonly app: App) {
    $effect(() => {
      if (!this.note || this.copied) return
      const said = setTimeout(() => (this.note = undefined), SAID_MS)
      return () => clearTimeout(said)
    })
  }

  get canvas(): HTMLCanvasElement | undefined {
    return this.#canvas
  }

  /** A screen of another shape has a canvas of its own, and a page that stands still sends nothing new. */
  set canvas(next: HTMLCanvasElement | undefined) {
    this.#canvas = next
    this.#paint(next)
  }

  #paint(canvas: HTMLCanvasElement | undefined): void {
    const bitmap = this.#picture
    if (!canvas || !bitmap) return
    canvas.width = bitmap.width
    canvas.height = bitmap.height
    canvas.getContext('2d')?.drawImage(bitmap, 0, 0)
  }

  /** Opens the line of a conversation. What it returns closes it. */
  connect(conversationId: string): () => void {
    const events = {
      told: (said: BrowserTold) => this.#told(said),
      picture: (jpeg: Blob, shown: () => void) => this.#draw(jpeg, shown),
      connected: (now: boolean) => (this.there = now),
    }
    const line = this.app.browserLine(conversationId, events, connectBrowser)
    this.#line = line
    return () => line.close()
  }

  send = (command: BrowserCommand): void => this.#line?.send(command)

  go(url: string): void {
    this.wrong = false
    this.send({ type: 'go', url })
  }

  /** What is read from the device goes to the page and is kept nowhere. */
  async paste(): Promise<void> {
    try {
      const text = await navigator.clipboard.readText()
      if (text) this.send({ type: 'input', input: { type: 'text', text } })
    } catch {
      this.note = t.browser.pasteRefused
    }
  }

  copy(): void {
    this.send({ type: 'copy' })
  }

  async #keep(text: string): Promise<void> {
    this.copied = undefined
    if (!text) return void (this.note = t.browser.nothingCopied)
    try {
      await navigator.clipboard.writeText(text)
      this.note = t.browser.copied
    } catch {
      this.note = t.browser.copyFailed
      this.copied = text
    }
  }

  #told(said: BrowserTold): void {
    if (said.type === 'state') this.page = said
    else if (said.type === 'text') this.text = said.text
    else if (said.type === 'notAddress') this.wrong = true
    else if (said.type === 'teaching') {
      this.teaching = said.steps ? { steps: said.steps, since: this.teaching?.since ?? Date.now() } : undefined
      // It is taken over to be shown, and this is told before the state that says so: a press
      // right away is not lost.
      if (said.steps) this.page = { ...this.page, held: true }
    }
    else if (said.type === 'learned') {
      this.taught = said
      this.teaching = undefined
    } else if (said.type === 'copied') void this.#keep(said.text)
    else if (said.type === 'tooManyTabs') this.note = t.browser.tooManyTabs
  }

  /** More than one is on its way: a small one may be decoded before a large one sent ahead of it. */
  #draw(jpeg: Blob, shown: () => void): void {
    const decoded = createImageBitmap(jpeg)
    const paint = (bitmap: ImageBitmap) => {
      this.#picture?.close()
      this.#picture = bitmap
      this.#paint(this.#canvas)
    }
    // The next one comes whether this one could be drawn or not.
    this.#painted = this.#painted.then(() => decoded.then(paint)).finally(shown).catch(() => {})
  }
}
