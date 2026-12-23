/** The computer of the made-up server, and what its owner chooses in its preparing. */
import { Refusal, type Computer, type PreparingQuestion, type Upkeep } from '../protocol'
import { WINDOW_CODE } from './places'

const GIGABYTE = 2 ** 30

const COMPUTER: Computer = { system: 'linux', memory: 16 * GIGABYTE, free: 66 * GIGABYTE, internet: true, browser: 'Chrome', contained: false }

export class DemoComputer {
  #upkeep: Upkeep = { autostart: true, folder: '~/anarchy-bot', needsCode: false }

  ask(question: Extract<PreparingQuestion, { type: 'computer' | 'upkeep' | 'setAutostart' | 'setBotsFolder' }>): Computer | Upkeep {
    if (question.type === 'computer') return COMPUTER
    if (question.type === 'setAutostart') {
      if (question.on && question.code !== WINDOW_CODE) throw new Refusal('wrongCode')
      this.#upkeep = { ...this.#upkeep, autostart: question.on }
    }
    if (question.type === 'setBotsFolder') {
      if (!/^[~/]/.test(question.path)) throw new Refusal('invalid')
      this.#upkeep = { ...this.#upkeep, folder: question.path }
    }
    return this.#upkeep
  }
}
