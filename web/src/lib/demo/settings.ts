/** The settings of the made-up computer, changed as the server would change them. */
import table from '../../../../crates/core/src/services.json' with { type: 'json' }
import {
  Refusal,
  type AccountInfo,
  type BotLevel,
  type AppChat,
  type CliEngine,
  type LinkedNext,
  type MovePlan,
  type Notices,
  type Registrable,
  type ServiceReport,
  type Settings,
  type SettingsQuestion,
} from '../protocol'
import { offersSignIn } from '../../engines/signIn'
import { isVault } from '../../shop/registration'
import { ENDING_KEY } from './keyed'

const DAY = 86_400_000

const at = (daysAgo: number, hour: number, minute: number): number => new Date().setHours(hour, minute, 0, 0) - daysAgo * DAY

const copy = (daysAgo: number) => ({ name: `anarchy-${daysAgo}.db`, at: at(daysAgo, 3, 0), bytes: 84_000_000 - daysAgo * 200_000 })
const copies = Array.from({ length: 14 }, (_, daysAgo) => copy(daysAgo))

const every = { requests: true, answers: true, routines: true, limit: true, reminders: true }

/** A key of the right shape, which subscribes nothing. */
const demoNotices: Notices = {
  push: every,
  telegram: every,
  whatsapp: every,
  slack: every,
  discord: every,
  withText: false,
  remindUnread: false,
  pushKey: 'BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8',
  subscribed: true,
  bot: { name: 'seu_time_bot', tied: true },
}

export const demoSettings: Settings = {
  programs: 'here',
  engines: [
    { engine: 'claude', installed: true, version: '2.1.0', account: 'login' },
    { engine: 'codex', installed: true, version: '0.72.0', account: 'key', keyEnd: '4f2a' },
  ],
  accounts: [
    { id: 'claude', engine: 'claude', name: '', chosen: true, account: 'login', command: 'claude auth login', window: true },
    {
      id: 'trabalho',
      engine: 'claude',
      name: 'Trabalho',
      account: 'login',
      command: "CLAUDE_CONFIG_DIR=/dados/contas/trabalho claude auth login",
      resetsAt: at(-1, 18, 0),
    },
    { id: 'codex', engine: 'codex', name: '', chosen: true, account: 'key', keyEnd: '4f2a', command: 'codex login', window: true },
  ],
  providers: [
    { id: 'llama', name: 'Llama local', address: 'http://localhost:11434/v1', models: ['llama4:8b'] },
    { id: 'roteador', name: 'OpenRouter', address: 'https://openrouter.ai/api/v1', keyEnd: '7ae3', models: ['qwen-4', 'mistral-4'] },
  ],
  choices: { autoSwitch: false, autoWait: false },
  limitUsd: 50,
  dayLimitUsd: 3,
  keptPercent: 20,
  spare: { engine: 'codex', model: 'GPT-5.6' },
  connectors: [
    { id: 'github', name: 'GitHub', address: 'https://api.githubcopilot.com/mcp/', on: true, tools: 14, signedIn: true },
    { id: 'agenda', name: 'Agenda', address: 'https://mcp.example.com/calendar', on: true, error: 'signInAgain' },
    { id: 'banco', name: 'Banco de teste', address: 'http://localhost:4000', on: true, tools: 3 },
  ],
  secrets: [
    { id: 'pix', name: 'Chave do Pix de teste', end: '91c0', agentIds: ['nina'] },
    { id: 'whatsapp', name: 'Token do WhatsApp', end: '7ae3', agentIds: ['tobias'] },
  ],
  backup: { daily: true, at: copies[0]?.at, bytes: copies[0]?.bytes, days: copies.map((one) => one.at), folder: '~/.local/share/anarchy/backups', copies },
  sessions: [
    { id: 'this', name: 'Chrome no Linux', at: Date.now(), current: true },
    { id: 'phone', name: 'Celular', at: at(1, 21, 14) },
  ],
  notices: demoNotices,
  registrations: [],
  google: { mail: [], calendar: [] },
  entry: { providers: [], down: false },
  terminal: { on: true, needsCode: false },
  linkCards: true,
}

/** A computer where nothing was set up yet. */
export const emptySettings: Settings = {
  engines: [
    { engine: 'claude', installed: true, version: '2.1.0' },
    { engine: 'codex', installed: false },
  ],
  accounts: [
    { id: 'claude', engine: 'claude', name: '', chosen: true, command: 'claude auth login', window: true },
    { id: 'codex', engine: 'codex', name: '', chosen: true, command: 'codex login', window: true },
  ],
  providers: [],
  choices: demoSettings.choices,
  connectors: [],
  secrets: [],
  backup: { daily: true, days: [], folder: demoSettings.backup.folder, copies: [] },
  sessions: demoSettings.sessions.slice(0, 1),
  notices: { ...demoNotices, subscribed: false, bot: undefined },
  registrations: [],
  google: { mail: [], calendar: [] },
  entry: { providers: [], down: false },
  terminal: demoSettings.terminal,
  linkCards: true,
}

/** A new server on a computer already signed in to Claude, as most that ran the tool before are. */
export const signedInSettings: Settings = {
  ...emptySettings,
  engines: emptySettings.engines.map((one) => (one.engine === 'claude' ? { ...one, account: 'login' } : one)),
}

/** And on one with neither program. */
export const toollessSettings: Settings = {
  ...emptySettings,
  engines: emptySettings.engines.map((one) => ({ engine: one.engine, installed: false })),
}

/** The same, on a server that takes only API keys. */
export const keysOnlySettings: Settings = {
  ...emptySettings,
  accounts: emptySettings.accounts.map((one) => ({ ...one, command: undefined, window: undefined })),
}

/** A tab away from the computer of the server, with an account to sign in and a tool to install. */
export const awaySettings: Settings = {
  ...demoSettings,
  engines: [{ engine: 'claude', installed: true, version: '2.1.354', account: 'login' }, { engine: 'codex', installed: false }],
  accounts: [
    { id: 'claude', engine: 'claude', name: '', chosen: true, account: 'login', command: 'claude auth login' },
    { id: 'trabalho', engine: 'claude', name: 'Trabalho', command: 'claude auth login' },
    { id: 'codex', engine: 'codex', name: '', chosen: true, command: 'codex login' },
  ],
}

/** The same, with a program of the makers that no longer opens. */
export const brokenSettings: Settings = {
  ...awaySettings,
  engines: [awaySettings.engines[0]!, { engine: 'codex', installed: false, broken: true }],
}

/** The settings with one tool there and opening. */
export const toolInstalled = (settings: Settings, engine: CliEngine): Settings => ({
  ...settings,
  engines: settings.engines.map((one) => (one.engine === engine ? { ...one, installed: true, broken: undefined } : one)),
})

/** The settings with how one account stands, which its engine tells as its own while in use. */
export function accountEntered(settings: Settings, id: string, account: AccountInfo['account']): Settings {
  const entered = settings.accounts.find((one) => one.id === id)
  if (!entered) return settings
  const change = { account, keyEnd: undefined }
  return {
    ...settings,
    accounts: settings.accounts.map((one) => (one.id === id ? { ...one, ...change } : one)),
    engines: settings.engines.map((one) => (entered.chosen && one.engine === entered.engine ? { ...one, ...change } : one)),
  }
}

/** As the drawings of the store have it: two services linked and one whose entry ended. */
export const storeSettings: Settings = {
  ...demoSettings,
  connectors: [
    // The one added by hand is at another address of GitHub, or it would count as the one of the store.
    ...demoSettings.connectors.map((one) => (one.id === 'github' ? { ...one, address: `${one.address}readonly` } : one)),
    { id: 'notion', name: 'Notion', address: 'https://mcp.notion.com/mcp', service: 'notion', on: true, tools: 12, signedIn: true, mine: true, bots: [{ agentId: 'tobias', level: 'asks' }] },
    {
      id: 'mercado-pago',
      name: 'Mercado Pago',
      address: 'https://mcp.mercadopago.com/mcp',
      service: 'mercado-pago',
      on: true,
      tools: 9,
      signedIn: true,
      bots: [
        { agentId: 'tobias', level: 'asks' },
        { agentId: 'lia', level: 'reads' },
      ],
    },
    { id: 'todoist', name: 'Todoist', address: 'https://ai.todoist.net/mcp', service: 'todoist', on: true, mine: true, error: 'signInAgain', bots: [{ agentId: 'nina', level: 'asks' }] },
  ],
}

/** The store once whoever runs the house registered what asks for it, and everything was linked. */
export const registeredSettings: Settings = {
  ...storeSettings,
  registrations: [
    { provider: 'google', house: true, shown: 'exemplo.apps.googleusercontent.com' },
    { provider: 'github', house: true, shown: 'Iv1.exemplo' },
    { provider: 'slack', house: true, shown: '1234.5678' },
    { provider: 'slackChat', house: true, shown: 'anarchy' },
    { provider: 'discord', house: true, shown: 'anarchy' },
    { provider: 'onepassword', house: false, shown: '4', agents: ['nina'] },
    { provider: 'bitwarden', house: false, shown: '2', agents: ['nina'] },
    { provider: 'protonpass', house: false, shown: '3', agents: [] },
  ],
  google: { account: 'marina@example.com', mail: [{ id: 'marina', name: 'marina@example.com', signedIn: true }], calendar: [{ id: 'marina', name: 'Google Agenda', signedIn: true }] },
  notices: { ...storeSettings.notices, slackBot: { name: 'anarchy', tied: true }, discordBot: { name: 'anarchy', tied: true } },
  connectors: [
    ...storeSettings.connectors,
    { id: 'google-drive', name: 'Google Drive', address: 'https://drivemcp.googleapis.com/mcp/v1self', service: 'google-drive', on: true, tools: 8, signedIn: true, mine: true, bots: [{ agentId: 'nina', level: 'reads' }] },
    { id: 'github', name: 'GitHub', address: 'https://api.githubcopilot.com/mcp/', service: 'github', on: true, tools: 26, signedIn: true, mine: true, bots: [{ agentId: 'tobias', level: 'asks' }] },
    { id: 'slack', name: 'Slack', address: 'https://mcp.slack.com/mcp', service: 'slack', on: true, tools: 14, signedIn: true, mine: true, bots: [{ agentId: 'lia', level: 'asks' }] },
    { id: 'composio', name: 'Composio', address: 'https://connect.composio.dev/mcp', service: 'composio', on: true, tools: 7, signedIn: true, mine: true, bots: [] },
    { id: 'zapier', name: 'Zapier', address: 'https://mcp.zapier.com/api/v1/connect', service: 'zapier', on: true, tools: 5, signedIn: true, mine: true, bots: [] },
  ],
}

/** After a list of the releases: one service moved, one does not answer and one left. */
export const listedSettings: Settings = {
  ...storeSettings,
  store: { down: ['canva'], gone: ['mercado-pago'] },
  connectors: storeSettings.connectors.map((one) => (one.id === 'notion' ? { ...one, listing: 'moved' } : one.id === 'mercado-pago' ? { ...one, listing: 'unchecked' } : one)),
}

/** The service of the demo that only takes programs it knows. */
const UNWELCOME_SERVICE = 'figma'

/** Links a service of the store, as far as the demo goes: what enters by the browser waits for the way back. */
export function linkService(settings: Settings, key: string, house: boolean): { settings: Settings; next: LinkedNext } {
  const service = table.services.find((one) => one.key === key)
  if (!service && key !== 'microsoft-mail') throw new Refusal('missing')
  if (key === UNWELCOME_SERVICE) return { settings, next: { state: 'unwelcome' } }
  // Entering by an account waits for the way back, as on a server. Microsoft's is of no service of the store.
  if (!service || (settings.entry.providers.length > 0 && service.enters === 'app'))
    return { settings, next: { state: 'visit', id: key, path: '/oauth/go?state=demo', host: 'accounts.google.com' } }
  const before = settings.connectors.find((one) => one.service === key && (one.mine === true) !== house)
  const id = before?.id ?? `${key}-${house ? 'house' : 'mine'}`
  // Gmail and Agenda are of an app: signing in to Google puts them there.
  if (service.enters === 'app') {
    const account = { id: key, name: 'marina@example.com', signedIn: true }
    const part = key === 'google-gmail' ? 'mail' : 'calendar'
    return { settings: { ...settings, google: { ...settings.google, account: account.name, [part]: [account] } }, next: { state: 'ready', id: key } }
  }
  const byBrowser = service.enters === 'browser'
  const connector = {
    id,
    name: service.name,
    address: service.address,
    service: key,
    on: true,
    mine: house ? undefined : (true as const),
    error: byBrowser ? (before?.error ?? ('signIn' as const)) : undefined,
    tools: byBrowser ? undefined : 3,
    bots: before?.bots,
  }
  const next: LinkedNext = byBrowser ? { state: 'visit', id, path: 'about:blank', host: 'contas.example.com' } : { state: 'ready', id }
  return { settings: { ...settings, connectors: replaced(settings.connectors, connector) }, next }
}

/** The bots of a service after some were given another level, or had it taken away. */
const releveled = (bots: BotLevel[] = [], levels: BotLevel[]): BotLevel[] => [
  ...bots.filter((one) => !levels.some((level) => level.agentId === one.agentId)),
  ...levels.filter((one) => one.level),
]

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

/** The way the account in use of an engine answers, which the engine tells as its own. */
function signedIn(settings: Settings, engine: CliEngine, change: Pick<AccountInfo, 'account' | 'keyEnd'>): Settings {
  const changed = <T extends { engine: CliEngine; chosen?: true }>(one: T, chosen: boolean): T =>
    one.engine === engine && chosen ? { ...one, ...change } : one
  return {
    ...settings,
    engines: settings.engines.map((one) => changed(one, true)),
    accounts: settings.accounts.map((one) => changed(one, one.chosen === true)),
  }
}

/** Puts an account in use, in the place of the other one of its engine. */
function chosen(settings: Settings, id: string): Settings {
  const next = settings.accounts.find((one) => one.id === id)
  if (!next) return settings
  const { engine } = next
  const accounts = settings.accounts.map((one) => (one.engine === engine ? { ...one, chosen: one.id === id || undefined } : one))
  return signedIn({ ...settings, accounts }, engine, { account: next.account, keyEnd: next.keyEnd })
}

export function replaced<T extends { id: string | number }>(list: T[], next: T): T[] {
  return list.some((one) => one.id === next.id) ? list.map((one) => (one.id === next.id ? next : one)) : [...list, next]
}

export const without = <T extends { id: string | number }>(list: T[], id: T['id']): T[] => list.filter((one) => one.id !== id)

/** What a made-up service says when tried: the silent address answers nothing. */
export const triedService = (address: string): ServiceReport =>
  address.startsWith(SILENT_ADDRESS) ? { models: [], problem: 'offline' } : { models: ['llama4:8b', 'qwen-4'] }

const withNotices = (settings: Settings, change: Partial<Notices>): Settings => ({
  ...settings,
  notices: { ...settings.notices, ...change },
})

/** As a server whose account offers the bot of Telegram by one touch. */
export const offeringOneTouch = (settings: Settings): Settings => withNotices(settings, { link: {} })

/** Drawn as a code to be read is, with its three corners; no camera reads it. */
const corner = (x: number, y: number) => `M${x} ${y}h7v7h-7zm1 1v5h5v-5zm1 1h3v3h-3z`
const phone = { open: 'https://t.me/seu_time_bot?start=K7QM4XWP', side: 21, path: [corner(0, 0), corner(14, 0), corner(0, 14), 'M9 9h3v3h-3zM14 14h2v2h-2zM17 17h4v4h-4z'].join('') }
const untiedBot = { name: 'seu_time_bot', tied: false, code: 'K7QM4XWP', phone }
/** As the server of Discord or of Slack says where the chat opens. */
const untiedChat = (way: AppChat) => ({ name: 'anarchy', tied: false, open: way === 'slack' ? 'https://slack.com/app_redirect?app=A123' : 'https://discord.com/users/500' })
const tiedChat = { name: 'anarchy', tied: true }
/** As once somebody wrote to the bot, whose number is the one in the middle. */
const TOLD = 47
/** As if more chats than a wait takes had written meanwhile, to show a wait that is over. */
const CROWDED = 81
const waited = { numbers: [23, TOLD, CROWDED] }
const botOfChat = (way: AppChat) => (way === 'slack' ? 'slackBot' : 'discordBot')
/** The registrations that are a chat, and whose. */
const CHAT_OF: Partial<Record<Registrable, AppChat>> = { slackChat: 'slack', discord: 'discord' }

function registered(settings: Settings, { provider, values, house, agents }: Extract<SettingsQuestion, { type: 'register' }>): Settings {
  const chat = CHAT_OF[provider]
  // A vault shows how much it holds; the rest, the bot or the client that was typed.
  const shown = isVault(provider) ? '3' : chat ? 'anarchy' : values.clientId!
  const one = { provider, house: !isVault(provider) || house === true, shown, agents }
  const rest = settings.registrations.filter((other) => other.provider !== provider || other.house !== one.house)
  const next = { ...settings, registrations: [...rest, one] }
  return chat ? withNotices(next, { [botOfChat(chat)]: untiedChat(chat) }) : next
}

function unregistered(settings: Settings, provider: Registrable, house: boolean): Settings {
  const chat = CHAT_OF[provider]
  const next = { ...settings, registrations: settings.registrations.filter((one) => one.provider !== provider || (isVault(provider) && one.house !== house)) }
  return chat ? withNotices(next, { [botOfChat(chat)]: undefined }) : next
}
const untiedNumber = {
  number: '+55 11 90000-0000',
  tied: false,
  code: 'H3NP8RTA',
  setup: { state: 'ready' as const },
}

/** The settings after the change asked for. */
export function changeSettings(settings: Settings, question: SettingsQuestion): Settings {
  switch (question.type) {
    case 'settings':
    // What the workspace says, not the settings.
    case 'setLargestFile':
      return settings
    case 'setKey':
      return signedIn(settings, question.engine, {
        account: question.key ? 'key' : undefined,
        keyEnd: question.key?.slice(-4),
      })
    case 'connect':
      return signedIn(settings, question.engine, { account: 'login' })
    case 'accountLeave':
      return accountEntered(settings, question.id, undefined)
    case 'putAccount': {
      const { id, engine, name, key } = question
      const before = settings.accounts.find((one) => one.id === id)
      const own = `${engine === 'claude' ? 'CLAUDE_CONFIG_DIR' : 'CODEX_HOME'}=/dados/contas/${id} ${engine} login`
      const command = before?.command ?? (offersSignIn(settings) ? own : undefined)
      const next: AccountInfo = { ...before, id, engine, name, command }
      if (key !== undefined) Object.assign(next, { account: key ? 'key' : undefined, keyEnd: key.slice(-4) || undefined })
      return { ...settings, accounts: replaced(settings.accounts, next) }
    }
    case 'useAccount':
      return chosen(settings, question.id)
    case 'moveAccount': {
      const moved = settings.accounts.find((one) => one.id === question.id)!
      const accounts = without(settings.accounts, question.id)
      const at = accounts.findIndex((one) => one.id === question.before)
      accounts.splice(at < 0 ? accounts.length : at, 0, moved)
      return { ...settings, accounts }
    }
    case 'removeAccount': {
      const removed = settings.accounts.find((one) => one.id === question.id)
      const kept = removed?.chosen ? chosen(settings, removed.engine) : settings
      return { ...kept, accounts: without(kept.accounts, question.id) }
    }
    case 'setAccountChoices': {
      const { autoSwitch, autoWait } = question
      return { ...settings, choices: { autoSwitch, autoWait } }
    }
    case 'putProvider': {
      const { id, name, address, key, models } = question
      const keyEnd = key?.slice(-4) ?? settings.providers.find((one) => one.id === id)?.keyEnd
      return { ...settings, providers: replaced(settings.providers, { id, name, address, keyEnd, models }) }
    }
    case 'removeProvider':
      return { ...settings, providers: without(settings.providers, question.id) }
    case 'setLimit':
      return { ...settings, limitUsd: question.limitUsd }
    case 'setDayLimit':
      return { ...settings, dayLimitUsd: question.limitUsd }
    case 'setKeptPercent':
      return { ...settings, keptPercent: question.percent || undefined }
    case 'setSpare':
      return { ...settings, spare: question.spare, spareAt: question.at ?? settings.spareAt }
    case 'putConnector': {
      const { id, name, address, on } = question
      if (address === SILENT_ADDRESS) throw new Refusal('offline')
      const before = settings.connectors.find((one) => one.id === id)
      const refused = address === REFUSED_ADDRESS || question.key === ENDING_KEY
      // Another key is tried again, so what the old one was told is forgotten.
      const error = refused ? ('refused' as const) : address === TYPED_CLIENT_ADDRESS ? ('signIn' as const) : question.key && question.byKey ? undefined : before?.error
      const tools = error ? undefined : (before?.tools ?? 2)
      const byKey = question.byKey ?? before?.byKey
      const command = question.command ?? before?.command
      return { ...settings, connectors: replaced(settings.connectors, { id, name, address, on, tools, error, signedIn: before?.signedIn, byKey, command }) }
    }
    case 'signOut':
      return signedTo(settings, question.id, false)
    case 'removeConnector':
    case 'unlinkService':
      return { ...settings, connectors: without(settings.connectors, question.id) }
    case 'setServiceLevels':
      return { ...settings, connectors: settings.connectors.map((one) => (one.id === question.id ? { ...one, bots: releveled(one.bots, question.levels) } : one)) }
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
    case 'setLinkCards':
      return { ...settings, linkCards: question.on }
    case 'setDailyBackup':
      return { ...settings, backup: { ...settings.backup, daily: question.on } }
    case 'setTerminal':
      return { ...settings, terminal: { ...settings.terminal, on: question.on } }
    case 'endSession':
      return { ...settings, sessions: without(settings.sessions, question.id) }
    case 'subscribe':
    case 'unsubscribe':
      return withNotices(settings, { subscribed: question.type === 'subscribe' })
    case 'setNotices':
      return withNotices(settings, { [question.way]: question.kinds })
    case 'setRemindUnread':
      return withNotices(settings, { remindUnread: question.on })
    case 'setNoticeText':
      return withNotices(settings, { withText: question.on })
    case 'linkTelegram':
      return withNotices(settings, { link: { phone } })
    case 'connectTelegram':
    case 'newTelegramCode':
      return withNotices(settings, { bot: untiedBot })
    case 'disconnectTelegram':
      return withNotices(settings, { bot: undefined })
    case 'connectWhatsapp':
    case 'retryWhatsapp':
      return withNotices(settings, { number: untiedNumber })
    case 'newWhatsappCode':
      return withNotices(settings, { number: untiedNumber })
    case 'disconnectWhatsapp':
      return withNotices(settings, { number: undefined })
    case 'untieChat':
      if (question.way === 'slack' || question.way === 'discord') return withNotices(settings, { [botOfChat(question.way)]: untiedChat(question.way) })
      return withNotices(settings, question.way === 'whatsapp' ? { number: untiedNumber } : { bot: untiedBot })
    case 'awaitChat':
      return withNotices(settings, { [botOfChat(question.way)]: { ...untiedChat(question.way), wait: waited } })
    // The window also says it once the chat is tied or the bot is gone, when there is no wait to end.
    case 'endChatWait':
      return settings.notices[botOfChat(question.way)]?.wait ? withNotices(settings, { [botOfChat(question.way)]: untiedChat(question.way) }) : settings
    case 'pickChatNumber': {
      const failed = question.number === CROWDED ? ('crowded' as const) : ('missed' as const)
      const missed = { ...untiedChat(question.way), wait: { numbers: [], failed } }
      return withNotices(settings, { [botOfChat(question.way)]: question.number === TOLD ? tiedChat : missed })
    }
    case 'register':
      return registered(settings, question)
    case 'unregister':
      return unregistered(settings, question.provider, question.house === true)
    case 'setVaultBots':
      return {
        ...settings,
        registrations: settings.registrations.map((one) => (one.provider === question.provider && one.house === (question.house === true) ? { ...one, agents: question.agents } : one)),
      }
  }
}

export const movePlan: MovePlan = {
  bytes: 86_400_000,
  files: 1240,
  folders: [
    { from: '~/Documentos/loja', to: 'loja', carried: 'whole' },
    { from: '~', to: 'ana', carried: 'tooBroad' },
  ],
  rebuilt: 2,
  links: 0,
  unreadable: 0,
  typedAgain: { secrets: ['GITHUB_TOKEN'], passwords: [], services: [], connectors: [], routines: [], items: ['Passaporte'], calendars: [], mail: [], elsewhere: 'https://exemplo.com' },
  needsCode: false,
}
