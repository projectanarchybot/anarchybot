/** The settings of the made-up computer, changed as the server would change them. */
import { Refusal, type Engine, type Notices, type Settings, type SettingsQuestion } from '../protocol'

const DAY = 86_400_000

const at = (daysAgo: number, hour: number, minute: number): number => new Date().setHours(hour, minute, 0, 0) - daysAgo * DAY

const copy = (daysAgo: number) => ({ name: `anarchy-${daysAgo}.db`, at: at(daysAgo, 3, 0), bytes: 84_000_000 - daysAgo * 200_000 })
const copies = Array.from({ length: 14 }, (_, daysAgo) => copy(daysAgo))

const every = { requests: true, answers: true, routines: true, limit: true }

/** A key of the right shape, which subscribes nothing. */
const demoNotices: Notices = {
  push: every,
  telegram: every,
  withText: false,
  pushKey: 'BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8',
  subscribed: true,
  bot: { name: 'seu_time_bot', tied: true },
}

export const demoSettings: Settings = {
  engines: [
    { engine: 'claude', installed: true, version: '2.1.0', account: 'login' },
    { engine: 'codex', installed: true, version: '0.72.0', account: 'key', keyEnd: '4f2a' },
  ],
  limitUsd: 50,
  connectors: [
    { id: 'github', name: 'GitHub', address: 'https://mcp.example.com/github', on: true, tools: 14, signedIn: true },
    { id: 'agenda', name: 'Agenda', address: 'https://mcp.example.com/calendar', on: true, error: 'signInAgain' },
    { id: 'banco', name: 'Banco de teste', address: 'http://localhost:4000', on: true, tools: 3 },
  ],
  secrets: [
    { id: 'pix', name: 'Chave do Pix de teste', end: '91c0', agentIds: ['nina'] },
    { id: 'whatsapp', name: 'Token do WhatsApp', end: '7ae3', agentIds: ['tobias'] },
  ],
  backup: { at: copies[0]?.at, bytes: copies[0]?.bytes, days: copies.map((one) => one.at), folder: '~/.local/share/anarchy/backups', copies },
  sessions: [
    { id: 'this', name: 'Chrome no Linux', at: Date.now(), current: true },
    { id: 'phone', name: 'Celular', at: at(1, 21, 14) },
  ],
  notices: demoNotices,
  terminal: { on: true, needsCode: false },
}

/** A computer where nothing was set up yet. */
export const emptySettings: Settings = {
  engines: [
    { engine: 'claude', installed: true, version: '2.1.0' },
    { engine: 'codex', installed: false },
  ],
  connectors: [],
  secrets: [],
  backup: { days: [], folder: demoSettings.backup.folder, copies: [] },
  sessions: demoSettings.sessions.slice(0, 1),
  notices: { ...demoNotices, subscribed: false, bot: undefined },
  terminal: demoSettings.terminal,
}

/** The address of a connector that never answers, to see how that is told. */
export const SILENT_ADDRESS = 'http://localhost:9'
/** One that refuses whatever it is sent. */
const REFUSED_ADDRESS = 'https://mcp.example.com/refused'
/** One that registers nobody by itself, so that a client has to be typed. */
export const TYPED_CLIENT_ADDRESS = 'https://mcp.example.com/typed'

/** The settings with what `id` waited for done, or undone. */
export function signedTo(settings: Settings, id: string | undefined, signedIn: boolean): Settings {
  const change = signedIn ? { signedIn: true as const, error: undefined, tools: 5 } : { signedIn: undefined, error: 'signIn' as const, tools: undefined }
  return { ...settings, connectors: settings.connectors.map((one) => (one.id === id ? { ...one, ...change } : one)) }
}

const withEngine = (settings: Settings, engine: Engine, change: Partial<Settings['engines'][number]>): Settings => ({
  ...settings,
  engines: settings.engines.map((one) => (one.engine === engine ? { ...one, ...change } : one)),
})

export function replaced<T extends { id: string }>(list: T[], next: T): T[] {
  return list.some((one) => one.id === next.id) ? list.map((one) => (one.id === next.id ? next : one)) : [...list, next]
}

export const without = <T extends { id: string }>(list: T[], id: string): T[] => list.filter((one) => one.id !== id)

const withNotices = (settings: Settings, change: Partial<Notices>): Settings => ({
  ...settings,
  notices: { ...settings.notices, ...change },
})

const untiedBot = { name: 'seu_time_bot', tied: false, code: 'K7QM4XWP' }

/** The settings after the change asked for. */
export function changeSettings(settings: Settings, question: SettingsQuestion): Settings {
  switch (question.type) {
    case 'settings':
      return settings
    case 'setKey':
      return withEngine(settings, question.engine, {
        account: question.key ? 'key' : undefined,
        keyEnd: question.key?.slice(-4),
      })
    case 'connect':
      return withEngine(settings, question.engine, { account: 'login' })
    case 'setLimit':
      return { ...settings, limitUsd: question.limitUsd }
    case 'putConnector': {
      const { id, name, address, on } = question
      if (address === SILENT_ADDRESS) throw new Refusal('offline')
      const before = settings.connectors.find((one) => one.id === id)
      const error = address === REFUSED_ADDRESS ? ('refused' as const) : address === TYPED_CLIENT_ADDRESS ? ('signIn' as const) : before?.error
      const tools = error ? undefined : (before?.tools ?? 2)
      return { ...settings, connectors: replaced(settings.connectors, { id, name, address, on, tools, error, signedIn: before?.signedIn }) }
    }
    // The demo server knows which one is being signed in.
    case 'finishSignIn':
      return settings
    case 'signOut':
      return signedTo(settings, question.id, false)
    case 'removeConnector':
      return { ...settings, connectors: without(settings.connectors, question.id) }
    case 'putSecret': {
      const { id, name, value, agentIds } = question
      const end = value?.slice(-4) ?? settings.secrets.find((one) => one.id === id)?.end ?? ''
      return { ...settings, secrets: replaced(settings.secrets, { id, name, end, agentIds }) }
    }
    case 'removeSecret':
      return { ...settings, secrets: without(settings.secrets, question.id) }
    case 'backUp': {
      const at = Date.now()
      // A name of its own: two copies of a day are two files.
      const made = { ...copy(0), name: `anarchy-${at}.db`, at }
      const { backup } = settings
      return {
        ...settings,
        backup: { ...backup, at: made.at, bytes: made.bytes, days: [made.at, ...backup.days], copies: [made, ...backup.copies] },
      }
    }
    case 'setTerminal':
      return { ...settings, terminal: { ...settings.terminal, on: question.on } }
    case 'endSession':
      return { ...settings, sessions: without(settings.sessions, question.id) }
    case 'subscribe':
    case 'unsubscribe':
      return withNotices(settings, { subscribed: question.type === 'subscribe' })
    case 'setNotices':
      return withNotices(settings, { [question.way]: question.kinds })
    case 'setNoticeText':
      return withNotices(settings, { withText: question.on })
    case 'connectTelegram':
    case 'newTelegramCode':
      return withNotices(settings, { bot: untiedBot })
    case 'disconnectTelegram':
      return withNotices(settings, { bot: undefined })
  }
}
