/** A terminal and an app of the made-up computer, to show the two panels without one. */
import type { DeskQuestion, TerminalEvents, TerminalLine, Terminals } from '../protocol'

/** Where the demo app of the preview is said to be. Nothing listens there: the tests answer in its place. */
const DEMO_APP = 'http://127.0.0.1:4174'

const BLUE = '\x1b[34m'
const GREEN = '\x1b[32m'
const DIM = '\x1b[90m'
const PLAIN = '\x1b[0m'
const PROMPT = `${BLUE}~/projetos/agenda-facil  corrige-pix${PLAIN}\r\n$ `
const SHOWN = [
  `${PROMPT}cargo test pagamento`,
  `${DIM}running 38 tests${PLAIN}`,
  `${GREEN}test checkout::cobra_uma_vez_so ... ok${PLAIN}`,
  `${GREEN}test checkout::valor_mudou ... ok${PLAIN}`,
  'test result: ok. 38 passed; 0 failed; finished in 11.84s',
  PROMPT,
].join('\r\n')

export class DemoDesk {
  #terminals: string[] = []
  #opened = 0

  respond(question: DeskQuestion, on: boolean): unknown {
    switch (question.type) {
      case 'openTerminal': {
        const opened = `demo-${++this.#opened}`
        this.#terminals = [...this.#terminals, opened]
        return this.#list(on, opened)
      }
      case 'closeTerminal':
        this.#terminals = this.#terminals.filter((id) => id !== question.id)
        return this.#list(on)
      case 'terminals':
        return this.#list(on)
      case 'previewPorts':
        return { on: true, ports: [5173], names: { 5173: 'Agenda Fácil' } }
      case 'openPreview':
        return `${DEMO_APP}${question.path}`
      case 'resizeTerminal':
        return undefined
    }
  }

  #list(on: boolean, opened?: string): Terminals {
    return { on, list: this.#terminals, ...(opened && { opened }) }
  }

  /** Shows what was run before, and repeats what is typed. */
  terminal(events: TerminalEvents): TerminalLine {
    const say = (text: string, replay: boolean) => events.output(new TextEncoder().encode(text), replay, () => {})
    // After the screen is ready to take it, as a socket would be.
    const timer = setTimeout(() => say(SHOWN, true))
    return {
      type: (bytes) => say(new TextDecoder().decode(bytes).replaceAll('\r', `\r\n${PROMPT}`), false),
      close: () => clearTimeout(timer),
    }
  }
}
