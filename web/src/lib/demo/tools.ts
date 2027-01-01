/** The tools of the made-up computer, installed a step further each time it is asked. */
import type { CliEngine, Installation, ToolInfo, ToolOffer, ToolQuestion, ToolsStatus, ToolTrial } from '../protocol'
import { isCliEngine, toolNames } from '../texts'
import { replaced, without } from './settings'

const MB = 1_000_000

const added: ToolInfo[] = [
  { id: 'gemini', name: 'Gemini CLI', version: '0.31', signedIn: true, licence: 'Apache 2.0', from: 'github.com' },
  { id: 'opencode', name: 'OpenCode', version: '1.0', signIn: true, licence: 'MIT', from: 'github.com' },
  {
    id: 'qwen',
    name: 'Qwen Code',
    version: '0.11',
    signedIn: true,
    newer: { version: '0.12', bytes: 31 * MB, summed: true },
    licence: 'Apache 2.0',
    from: 'github.com',
  },
]

const offers: ToolOffer[] = [
  { id: 'kimi', name: 'Kimi Code', licence: 'MIT', from: 'code.kimi.com', bytes: 196 * MB },
  { id: 'cline', name: 'Cline', licence: 'Apache 2.0', from: 'registry.npmjs.org', bytes: 12 * MB, lacksNode: true },
  { id: 'antigravity', name: 'Antigravity', licence: '', from: 'antigravity.google', bytes: 128 * MB },
]

/** What a command holding this word is found to do. */
const TRIALS: [string, ToolTrial][] = [
  ['calada', { answered: false, signedIn: false }],
  ['afoita', { answered: true, signedIn: true, asks: false }],
]

export class DemoTools {
  #added = added
  #offers = offers
  #installing?: Installation
  #programs: ToolsStatus['programs']
  /** No download arrives. */
  offline = false
  readonly #installed: (engine: CliEngine) => void

  /** With `news`, a newer Claude Code is out. `installed` hears when a program of a maker is in. */
  constructor(news: boolean, installed: (engine: CliEngine) => void) {
    this.#programs = news ? [{ engine: 'claude', newer: '2.1.357' }] : []
    this.#installed = installed
  }

  answer(question: Exclude<ToolQuestion, { type: 'setNewBot' }>, ownAllowed: boolean): ToolsStatus | ToolTrial {
    switch (question.type) {
      case 'tryTool':
        return TRIALS.find(([word]) => question.command.includes(word))?.[1] ?? { answered: true, signedIn: true, asks: true }
      case 'tools':
        this.#goOn()
        break
      case 'installTool':
      case 'updateTool':
        this.#start(question.id)
        break
      case 'removeTool':
        this.#added = without(this.#added, question.id)
        break
      case 'stopInstalling':
        this.#installing = undefined
        break
      case 'saveTool': {
        const { id = question.name, name, command } = question
        this.#added = replaced(this.#added, { id, name, command, signedIn: true })
      }
    }
    return { added: this.#added, offers: this.#offers, installing: this.#installing, ownAllowed, programs: this.#programs }
  }

  /** The made-up person entered on the page of its maker. */
  signedIn(id: string): void {
    this.#added = this.#added.map((one) => (one.id === id ? { ...one, signIn: undefined, signedIn: true as const } : one))
  }

  #start(id: string): void {
    const offer = this.#offers.find((one) => one.id === id)
    const tool = this.#added.find((one) => one.id === id)
    const name = isCliEngine(id) ? toolNames[id] : (offer?.name ?? tool?.name)
    const total = isCliEngine(id) ? 200 * MB : (offer?.bytes ?? tool?.newer?.bytes)
    if (name) this.#installing = { id, name, done: 0, total, step: 'download' }
  }

  /** Downloads in two steps, checks in two and is then there. */
  #goOn(): void {
    const one = this.#installing
    if (!one) return
    if (this.offline) {
      this.#installing = { ...one, failed: 'network' }
      return
    }
    const total = one.total ?? 0
    const done = one.done + total / 2
    if (done < 2 * total) {
      this.#installing = { ...one, done, step: done < total ? 'download' : 'check' }
      return
    }
    this.#installing = undefined
    if (isCliEngine(one.id)) {
      this.#programs = this.#programs.filter(({ engine }) => engine !== one.id)
      this.#installed(one.id)
      return
    }
    const tool = this.#added.find(({ id }) => id === one.id)
    if (tool) {
      this.#added = replaced(this.#added, { ...tool, version: tool.newer?.version, newer: undefined })
      return
    }
    const offer = this.#offers.find(({ id }) => id === one.id)
    if (!offer) return
    this.#offers = without(this.#offers, offer.id)
    const { id, name, licence, from } = offer
    this.#added = [...this.#added, { id, name, version: '1.0', signIn: true, licence, from }]
  }
}
