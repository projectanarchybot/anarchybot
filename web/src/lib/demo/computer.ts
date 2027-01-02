/** The computer of the made-up server, and what its owner chooses in its preparing. */
import { address } from './data'
import { Refusal, type Computer, type OwnBrowser, type PreparingQuestion, type Upkeep } from '../protocol'
import { WINDOW_CODE } from './places'

const GIGABYTE = 2 ** 30
/** Another state of the sleep of the computer than the usual one, asked in the address. */
const AWAKE = (address?.get('awake') ?? 'off') as Upkeep['awake']
/** With `awake=refused`, what the button beside the refusal does. */
const FIX = (address?.get('fix') ?? undefined) as Upkeep['awakeFix']

/** What is missing of the computer, asked in the address: `offline` or `nobrowser`. */
const MISSING = address?.get('computer')
/** With `nobrowser`, the download of the browser of the bots did not go through. */
export const OWN_BROWSER: OwnBrowser | undefined = MISSING === 'nobrowser' ? { state: 'failed', failed: 'network' } : undefined
/** What it calls itself, which the server goes by while nobody names it. */
export const COMPUTER_NAME = 'marina-pc'

const COMPUTER: Computer = {
  system: 'linux',
  memory: 16 * GIGABYTE,
  free: 66 * GIGABYTE,
  internet: MISSING !== 'offline',
  browser: MISSING === 'nobrowser' ? undefined : 'Chrome',
  contained: false,
}

export class DemoComputer {
  #upkeep: Upkeep = { autostart: true, awake: AWAKE, awakeFix: AWAKE === 'refused' ? FIX : undefined, folder: '~/anarchy-bot', opening: { window: true, icon: true }, needsCode: false }

  ask(question: Extract<PreparingQuestion, { type: 'computer' | 'upkeep' | 'setAutostart' | 'setAwake' | 'setBotsFolder' | 'setOpening' }>): Computer | Upkeep {
    if (question.type === 'computer') return COMPUTER
    if (question.type === 'setAwake' && question.fix) {
      // Settings that open change nothing by themselves.
      if (this.#upkeep.awakeFix === 'allow') this.#upkeep = { ...this.#upkeep, awake: 'held', awakeFix: undefined }
    } else if (question.type === 'setAutostart' || question.type === 'setAwake') {
      // What the site confirms has a dot, which no code of the window has.
      if (question.on && question.code !== WINDOW_CODE && !question.code?.includes('.')) throw new Refusal('wrongCode')
      const kept = question.type === 'setAutostart' ? { autostart: question.on } : { awake: question.on ? ('held' as const) : ('off' as const), awakeFix: undefined }
      this.#upkeep = { ...this.#upkeep, ...kept }
    }
    if (question.type === 'setBotsFolder') {
      if (!/^[~/]/.test(question.path)) throw new Refusal('invalid')
      this.#upkeep = { ...this.#upkeep, folder: question.path }
    }
    if (question.type === 'setOpening') {
      const { window, icon } = question
      this.#upkeep = { ...this.#upkeep, opening: { window, icon } }
    }
    return this.#upkeep
  }
}
