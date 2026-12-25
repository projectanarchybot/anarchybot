import type { BotDefaults, BotWays, General, GeneralQuestion, ProgramState } from '../protocol'
import { address, at } from './data'

const DEFAULTS: BotWays = { account: { engine: 'claude', model: 'Opus 5.6' }, web: true, files: 'act' }
const OTHER_ACCOUNT: BotWays['account'] = { engine: 'codex', model: 'GPT-5.6' }

/** Eleven bots, as the drawing counts them: two have a way of their own for each thing but the web. */
function drawnBots(second: string): BotDefaults['bots'] {
  const rest = Array.from({ length: 9 }, (_, index) => ({ agentId: `bot-${index}`, ...DEFAULTS, ...(index > 5 && { files: 'ask' as const }) }))
  return [{ agentId: 'ivo', ...DEFAULTS, account: OTHER_ACCOUNT, files: 'read' }, { agentId: second, ...DEFAULTS, account: OTHER_ACCOUNT, files: 'none' }, ...rest]
}

function counted(current: BotWays, bots: BotDefaults['bots'], canUndo: boolean): BotDefaults {
  const follow = {
    account: bots.filter((bot) => bot.account.model === current.account.model).length,
    web: bots.filter((bot) => bot.web === current.web).length,
    files: bots.filter((bot) => bot.files === current.files).length,
  }
  return { current, follow, bots, canUndo }
}

const BROUGHT: Pick<NonNullable<ProgramState['changes']>, 'pt' | 'en'> = {
  pt: [
    { icon: 'calendar', title: 'Aviso de horários que se chocam', text: 'O bot avisa antes e sugere outro horário.' },
    { icon: 'file', title: 'Formulário por link', text: 'Quem responde não precisa de conta.' },
    { icon: 'shield', title: 'Consertos', text: 'O microfone volta sozinho depois de uma ligação.' },
  ],
  en: [
    { icon: 'calendar', title: 'Warning of clashing times', text: 'The bot says so beforehand and offers another time.' },
    { icon: 'file', title: 'A form by link', text: 'Whoever answers needs no account.' },
    { icon: 'shield', title: 'Fixes', text: 'The microphone comes back by itself after a call.' },
  ],
}

/** The card of the program as the drawing shows it, and each of its other states, picked by the address. */
function drawnProgram(state: string | null | undefined): ProgramState {
  const running: ProgramState = { version: '1.4', lookedAt: at(6, 0), selfUpdate: true, contained: false, atNight: false, test: false, changes: { version: '1.4', ...BROUGHT } }
  const back = { ...running, version: '1.4.2' }
  switch (state) {
    case 'new':
      return { ...back, latest: '1.5', changes: { version: '1.5', ...BROUGHT } }
    case 'back':
      return { ...back, changes: undefined, wentBack: { version: '1.5' } }
    case 'apart':
      return { ...back, changes: undefined, wentBack: { version: '1.5', apartSince: at(9, 12) } }
    case 'stopped':
      return { ...running, changes: undefined, stopped: '1.5' }
    case 'contained':
      return { ...running, contained: true, changes: undefined }
    default:
      return running
  }
}

/** The general settings of the drawing, kept and changed as the server would. */
export class DemoGeneral {
  #now: Required<General>
  #before: BotDefaults | undefined

  constructor(second: string) {
    this.#now = {
      time: { zone: 'America/Sao_Paulo' },
      program: drawnProgram(address?.get('program')),
      map: { on: true, sentAt: at(9, 12), next: { version: '1.4.1', system: 'linux', first: { day: true, week: false, month: false, ever: false } } },
      pace: { atOnce: null, automatic: 4, planFirst: true, learns: true, outsideOnTouch: true, shortcuts: true },
      defaults: counted(DEFAULTS, drawnBots(second), false),
      atWork: [{ agentId: 'tobias', title: 'conferindo os preços' }],
      running: [
        { pid: 4100, agentId: 'tobias', seconds: 7200, command: 'Servidor da planilha' },
        { pid: 4200, agentId: 'dora', seconds: 240, command: 'Baixando as receitas' },
      ],
    }
  }

  /** Who does not take care of the installation is only told the clock. */
  answer(question: GeneralQuestion, keeper: boolean): General {
    this.#change(question)
    return keeper ? { ...this.#now } : { time: this.#now.time }
  }

  #change(question: GeneralQuestion): void {
    const now = this.#now
    switch (question.type) {
      case 'setPace':
        now.pace = { ...question.pace, automatic: now.pace?.automatic ?? 4 }
        break
      case 'setTimeZone':
        now.time = question.zone === null ? { zone: 'America/Sao_Paulo' } : { zone: question.zone, fixed: question.zone }
        break
      case 'lookProgram':
        now.program = { ...now.program!, lookedAt: Date.now() }
        break
      case 'setSelfUpdate':
        now.program = { ...now.program!, selfUpdate: question.on }
        break
      case 'setUpdates':
        now.program = { ...now.program!, atNight: question.atNight, test: question.test }
        break
      case 'setUsageMap':
        now.map = { ...now.map!, on: question.on }
        break
      case 'restart':
        now.program = { ...now.program!, busy: 'restarting' }
        break
      case 'stopProgram':
        now.running = now.running.filter((one) => one.pid !== question.pid)
        break
      case 'setBotDefault': {
        const before = now.defaults!
        const { current } = before
        const changes = (bot: BotWays) =>
          question.way === 'account' ? bot.account.model === current.account.model : bot[question.way] === current[question.way]
        const next = { [question.way]: question.value }
        // Giving more is only for the bots picked one by one.
        const looser = question.way === 'web' ? question.value && !current.web : question.way === 'files' && question.value === 'act'
        const bots = before.bots.map((bot) => (question.agents.includes(bot.agentId) || (!looser && changes(bot)) ? { ...bot, ...next } : bot))
        this.#before = before
        now.defaults = counted({ ...current, ...next }, bots, true)
        break
      }
      case 'undoBotDefault':
        if (this.#before) now.defaults = { ...this.#before, canUndo: false }
        break
    }
  }
}
