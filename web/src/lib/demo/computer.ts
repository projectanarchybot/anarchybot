/** The computer of the made-up server, and what its owner chooses in its preparing. */
import { address } from './data'
import { Refusal, type Computer, type PreparingQuestion, type Upkeep } from '../protocol'
import { WINDOW_CODE } from './places'

const GIGABYTE = 2 ** 30
/** Another state of the sleep of the computer than the usual one, asked in the address. */
const AWAKE = (address?.get('awake') ?? 'off') as Upkeep['awake']

const COMPUTER: Computer = { system: 'linux', memory: 16 * GIGABYTE, free: 66 * GIGABYTE, internet: true, browser: 'Chrome', contained: false }

export class DemoComputer {
  #upkeep: Upkeep = { autostart: true, awake: AWAKE, folder: '~/anarchy-bot', needsCode: false }

  ask(question: Extract<PreparingQuestion, { type: 'computer' | 'upkeep' | 'setAutostart' | 'setAwake' | 'setBotsFolder' }>): Computer | Upkeep {
    if (question.type === 'computer') return COMPUTER
    if (question.type === 'setAutostart' || question.type === 'setAwake') {
      if (question.on && question.code !== WINDOW_CODE) throw new Refusal('wrongCode')
      const kept = question.type === 'setAutostart' ? { autostart: question.on } : { awake: question.on ? ('held' as const) : ('off' as const) }
      this.#upkeep = { ...this.#upkeep, ...kept }
    }
    if (question.type === 'setBotsFolder') {
      if (!/^[~/]/.test(question.path)) throw new Refusal('invalid')
      this.#upkeep = { ...this.#upkeep, folder: question.path }
    }
    return this.#upkeep
  }
}
