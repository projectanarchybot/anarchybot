/** The computer of the made-up server, and what its owner chooses in its preparing. */
import { Refusal, type Care, type Computer, type PreparingQuestion } from '../protocol'
import { WINDOW_CODE } from './places'

const GIGABYTE = 2 ** 30

const COMPUTER: Computer = { system: 'linux', memory: 16 * GIGABYTE, free: 66 * GIGABYTE, internet: true, browser: 'Chrome', contained: false }

export class DemoCare {
  #care: Care = { autostart: true, folder: '~/anarchy-bot', needsCode: false }

  ask(question: Extract<PreparingQuestion, { type: 'computer' | 'care' | 'setAutostart' | 'setBotsFolder' }>): Computer | Care {
    if (question.type === 'computer') return COMPUTER
    if (question.type === 'setAutostart') {
      if (question.on && question.code !== WINDOW_CODE) throw new Refusal('wrongCode')
      this.#care = { ...this.#care, autostart: question.on }
    }
    if (question.type === 'setBotsFolder') {
      if (!/^[~/]/.test(question.path)) throw new Refusal('invalid')
      this.#care = { ...this.#care, folder: question.path }
    }
    return this.#care
  }
}
