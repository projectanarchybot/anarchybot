/** The addresses of the app, which live after the `#`. */

/** `id` is absent on the list of agents and `NEW_AGENT_ID` on the form of a new one. */
export type Route =
  /** `desk` is what the icon by the clock, or the window of the program, opens over it. */
  | { page: 'home'; desk?: keyof typeof DESK }
  /** Back from the site of the account, with what it gave: a grant to join, or a confirmation. */
  | { page: 'returned'; kind: 'joined' | 'confirmed'; value: string }
  /** `messageId` is the message a link leads to. */
  | { page: 'conversation'; id: string; messageId?: string }
  /** The browser of a conversation. */
  | { page: 'browser'; id: string }
  /** The call with the bot of a conversation, while it is on. */
  | { page: 'call'; id: string }
  /** Where the meeting of a group is marked; `id` is the conversation. */
  | { page: 'meeting'; id: string }
  /** `made` shows what the bot of `id` already made, in place of its profile; `part` comes into sight on it. */
  | { page: 'agents'; id?: string; suggestedName?: string; made?: true; part?: string }
  /** The subjects of the bot of `id`, and its tables. */
  | { page: 'subjects' | 'tables'; id: string }
  /** The pinned messages of the conversation of `id`. */
  | { page: 'pins'; id: string }
  | { page: 'table'; id: string }
  /** The pages the bots keep: `id` is absent on the list alone. */
  | { page: 'paginas'; id?: string }
  /** `id` is absent on the list alone and `NEW_ROUTINE_ID` on the form of a new one. */
  | { page: 'routines'; id?: string }
  /**
   * The board: `id` is a task being changed, `NEW_TASK_ID` a new one, and `parts` shows its hurry
   * and its parts beside the board.
   */
  | { page: 'board'; id?: string; parts?: true }
  /** `id` is absent on the list alone and `NEW_AUTOMATION_ID` on the form of a new one. */
  | { page: 'automations'; id?: string }
  /** Beside the routines: `id` is absent on the list alone and `NEW_FLOW_ID` on a new one. */
  | { page: 'flows'; id?: string }
  /** `id` is a page and `NEW_PAGE_ID` the form of a new one; `notes` is the agent whose notes are shown. */
  | { page: 'memory'; id?: string; notes?: string; suggestedTitle?: string }
  /**
   * `id` is a skill or the suggestion of a new one, and `NEW_SKILL_ID` the form of a new one.
   * `mode` shows the whole text: `change` with the suggestion written in it.
   */
  | { page: 'skills'; id?: string; mode?: 'open' | 'change' }
  /** What the bots know of the person and what they keep, in its parts. */
  | { page: 'about'; part: AboutPart }
  /** A folder of conversations, a screen of its own on a phone. */
  | { page: 'folder'; id: string }
  | { page: 'usage' }
  /** The limits of the accounts, a screen of its own on a phone. */
  | { page: 'limits' }
  /** A screen of its own on a phone; elsewhere it is beside the conversation. */
  | { page: 'panel'; name: PanelName }
  /** The bots and groups to talk to: a screen of its own on a phone, beside the latest elsewhere. */
  | { page: 'chats' }
  /** `id` is absent on the week alone, and `LINK_ID` where a calendar is linked. */
  | { page: 'agenda'; id?: string }
  /** `id` is a message or a draft, and `LINK_ID` where an account is linked. */
  | { page: 'email'; id?: string }
  | { page: 'money' }
  /** `id` is the file open beside the list, a screen of its own on a phone. */
  | { page: 'files'; id?: string }
  | { page: 'health' }
  /** `id` is a list of the person, or `@` and a kind for one of the ready ones; absent for the lists. */
  | { page: 'lists'; id?: string }
  /** Where a team is put together; with an `id`, the panel of the team of that group, or how it did. */
  | { page: 'team'; id?: string; performance?: true }
  /** How all the bots of the person did. */
  | { page: 'performance' }
  /** Every app, and which are in the bar. */
  | { page: 'apps' }
  /** The store: services, skills and the ready bots, routines and flows. Without a view, its front. */
  | { page: 'prontos'; view?: StoreView }
  /** What was shared to the program, waiting to be told what to do with, over home. */
  | { page: 'share' }
  /** `group` asks for one card, and `section` for a section as a whole. */
  | { page: 'settings'; group?: SettingsGroup; section?: SettingsSection; card?: SettingsCardName }

export const SETTINGS_GROUPS = ['modelos', 'servicos', 'ferramentas', 'limite', 'avisos', 'conectores', 'cofre', 'senhas', 'dados', 'backup', 'pessoas', 'acesso', 'confianca', 'lugar'] as const
export type SettingsGroup = (typeof SETTINGS_GROUPS)[number]

/** The sections of the settings with an address of their own: the other three are the groups of the same name. */
export const SETTINGS_SECTIONS = ['perfil', 'aparencia', 'sugestoes', 'permissoes', 'dispositivos', 'provedores', 'bots', 'servidor'] as const
export type SettingsSection = (typeof SETTINGS_SECTIONS)[number] | 'avisos' | 'dados' | 'pessoas'
/** The cards of the server with an address of their own, which its notices lead to. */
export const SETTINGS_CARDS = ['tudo', 'programa', 'certo', 'sozinho', 'espaco', 'horario', 'fora', 'antigas', 'denuncias', 'outrosApps', 'servidores', 'terminal'] as const
export type SettingsCardName = (typeof SETTINGS_CARDS)[number]

export const NEW_CONVERSATION = '#/nova'
export const AGENTS = '#/agentes'
export const NEW_AGENT_ID = 'novo'
/** In the place of the id of an agent: who can ask whom. */
export const CHART_ID = 'organograma'
export const ROUTINES = '#/rotinas'
export const NEW_ROUTINE_ID = 'nova'
export const FLOWS = '#/fluxos'
export const NEW_FLOW_ID = 'novo'
export const BOARD = '#/quadro'
export const NEW_TASK_ID = 'nova'
export const PERFORMANCE = '#/rendimento'
export const AUTOMATIONS = '#/automacoes'
export const NEW_AUTOMATION_ID = 'nova'
export const AGENDA = '#/agenda'
export const EMAIL = '#/email'
/** In the place of an id: where a calendar or an account is linked. */
export const LINK_ID = 'ligar'
export const ABOUT = '#/sobre'
export const ABOUT_PARTS = { known: ABOUT, documents: `${ABOUT}/documentos`, forgotten: `${ABOUT}/esquecidas` } as const
export type AboutPart = keyof typeof ABOUT_PARTS
export const MEMORY = '#/memoria'
export const NEW_PAGE_ID = 'nova'
export const SKILLS = '#/skills'
export const NEW_SKILL_ID = 'nova'
export const SETTINGS = '#/configuracoes'
export const USAGE = '#/uso'
export const LIMITS = '#/limites'
export const CHATS = '#/conversas'
export const APPS = '#/apps'
export const READY = '#/prontos'
/** The parts of the store, as each is written in its address. */
const STORE_VIEWS = { services: 'servicos', bots: 'bots', skills: 'habilidades', routines: 'rotinas' } as const
export type StoreView = keyof typeof STORE_VIEWS
export const storeHref = (view?: StoreView): string => (view ? `${READY}/${STORE_VIEWS[view]}` : READY)
export const PAGES = '#/paginas'
export const TEAM = '#/equipe'
export const teamHref = (conversationId: string): string => `${TEAM}/${encodeURIComponent(conversationId)}`
export const teamPerformanceHref = (conversationId: string): string => `${teamHref(conversationId)}/rendimento`
export const livePageHref = (id: string): string => `${PAGES}/${encodeURIComponent(id)}`
export const MONEY = '#/dinheiro'
export const LISTS = '#/listas'
export const HEALTH = '#/saude'
export const FILES = '#/arquivos'
export const fileHref = (id: string): string => `${FILES}/${encodeURIComponent(id)}`
/** Before the kind of a list that comes ready, so that it is none of the person's. */
export const READY_LIST = '@'
export const listHref = (id: string): string => `${LISTS}/${encodeURIComponent(id)}`
export const SHARE = '#/compartilhar'
/** Home, with the microphone already open: the shortcut of the installed program. */
export const TALK = '#/falar'
/** The dialog of a new conversation, with one of the bots already in it. */
export const newConversationHref = (agentId: string): string => `${NEW_CONVERSATION}/${encodeURIComponent(agentId)}`
/** Whether an address asks for that dialog, and with whom. */
export const composingIn = (hash: string): { agentId?: string } | undefined => {
  if (hash === NEW_CONVERSATION) return {}
  const agentId = hash.startsWith(`${NEW_CONVERSATION}/`) ? hash.slice(NEW_CONVERSATION.length + 1) : undefined
  return agentId === undefined ? undefined : { agentId: decodeURIComponent(agentId) }
}
export type PanelName = 'terminal' | 'preview'
export const panelHref = (name: PanelName) => `#/painel/${name}`

export const settingsHref = (part: SettingsGroup | SettingsSection | SettingsCardName): string => `${SETTINGS}/${part}`
export const conversationHref = (id: string): string => `#/conversa/${encodeURIComponent(id)}`
export const browserHref = (id: string): string => `#/navegador/${encodeURIComponent(id)}`
export const callHref = (id: string): string => `#/ligacao/${encodeURIComponent(id)}`
export const meetingHref = (id: string): string => `#/reuniao/${encodeURIComponent(id)}`
export const folderHref = (id: string): string => `#/pasta/${encodeURIComponent(id)}`
export const routineHref = (id: string): string => `${ROUTINES}/${encodeURIComponent(id)}`
export const mailHref = (id: string): string => `${EMAIL}/${encodeURIComponent(id)}`
export const flowHref = (id: string): string => `${FLOWS}/${encodeURIComponent(id)}`
export const taskHref = (id: string): string => `${BOARD}/${encodeURIComponent(id)}`
export const partsHref = (id: string): string => `${taskHref(id)}/partes`
export const automationHref = (id: string): string => `${AUTOMATIONS}/${encodeURIComponent(id)}`
export const pageHref = (id: string): string => `${MEMORY}/${encodeURIComponent(id)}`
export const notesHref = (agentId: string): string => `${MEMORY}/notas/${encodeURIComponent(agentId)}`
/** The form of a new page, with the title a link was looking for. */
export const newPageHref = (title = ''): string => pageHref(NEW_PAGE_ID) + (title && `?titulo=${encodeURIComponent(title)}`)
const SKILL_MODES = { open: 'abrir', change: 'mudar' } as const
export const skillHref = (id: string, mode?: keyof typeof SKILL_MODES): string =>
  `${SKILLS}/${encodeURIComponent(id)}` + (mode ? `/${SKILL_MODES[mode]}` : '')
export const agentHref = (id: string): string => `${AGENTS}/${encodeURIComponent(id)}`
export const agentPartHref = (id: string, part: string): string => `${agentHref(id)}?parte=${part}`
export const subjectsHref = (agentId: string): string => `#/assuntos/${encodeURIComponent(agentId)}`
export const pinsHref = (conversationId: string): string => `#/fixadas/${encodeURIComponent(conversationId)}`
export const tablesHref = (agentId: string): string => `#/tabelas/${encodeURIComponent(agentId)}`
export const tableHref = (id: string): string => `#/tabela/${encodeURIComponent(id)}`
export const madeHref = (agentId: string): string => `${agentHref(agentId)}/feito`
export const CHART = agentHref(CHART_ID)
/** The form of a new agent, with the name the person was looking for. */
export const newAgentHref = (name = ''): string => agentHref(NEW_AGENT_ID) + (name && `?nome=${encodeURIComponent(name)}`)

const DESK = { phone: '#/celular', stop: '#/parar', window: '#/janela' } as const

/** What the search keeps at the end of an address, and no page reads. */
export const SEARCH_MARK = '?busca='
/** What was being written, brought from the same page without a lock. */
export const CARRIED_MARK = '?levado='

export function readRoute(address: string): Route {
  const [hash = ''] = (address.split(CARRIED_MARK)[0] ?? '').split(SEARCH_MARK)
  const desk = (Object.keys(DESK) as (keyof typeof DESK)[]).find((one) => DESK[one] === hash)
  if (desk) return { page: 'home', desk }
  const [, conversation, message] = /^#\/conversa\/([^/]+)(?:\/(.+))?$/.exec(hash) ?? []
  if (conversation) return { page: 'conversation', id: decodeURIComponent(conversation), ...(message && { messageId: decodeURIComponent(message) }) }
  const [, kind, value] = /^#\/(joined|confirmed)\/(.+)$/.exec(hash) ?? []
  if (kind && value) return { page: 'returned', kind: kind as 'joined' | 'confirmed', value }
  const [, inside, of] = /^#\/(assuntos|fixadas|tabelas|tabela)\/(.+)$/.exec(hash) ?? []
  if (inside && of) {
    const page = ({ assuntos: 'subjects', fixadas: 'pins', tabelas: 'tables', tabela: 'table' } as const)[inside as 'assuntos' | 'fixadas' | 'tabelas' | 'tabela']
    return { page, id: decodeURIComponent(of) }
  }
  const browser = /^#\/navegador\/(.+)$/.exec(hash)?.[1]
  if (browser) return { page: 'browser', id: decodeURIComponent(browser) }
  const call = /^#\/ligacao\/(.+)$/.exec(hash)?.[1]
  if (call) return { page: 'call', id: decodeURIComponent(call) }
  const meeting = /^#\/reuniao\/(.+)$/.exec(hash)?.[1]
  if (meeting) return { page: 'meeting', id: decodeURIComponent(meeting) }
  const folder = /^#\/pasta\/(.+)$/.exec(hash)?.[1]
  if (folder) return { page: 'folder', id: decodeURIComponent(folder) }
  if (hash === USAGE) return { page: 'usage' }
  if (hash === LIMITS) return { page: 'limits' }
  if (hash === CHATS) return { page: 'chats' }
  if (hash === APPS) return { page: 'apps' }
  if (hash === READY) return { page: 'prontos' }
  // What was the page of the connectors is in the store now.
  const view = hash === settingsHref('conectores') ? 'services' : (Object.keys(STORE_VIEWS) as StoreView[]).find((one) => storeHref(one) === hash)
  if (view) return { page: 'prontos', view }
  if (hash === MONEY) return { page: 'money' }
  if (hash === HEALTH) return { page: 'health' }
  const team = /^#\/equipe(?:\/([^/]+)(\/rendimento)?)?$/.exec(hash)
  if (team) return { page: 'team', id: team[1] && decodeURIComponent(team[1]), ...(team[2] && { performance: true }) }
  if (hash === PERFORMANCE) return { page: 'performance' }
  const lists = /^#\/listas(?:\/(.+))?$/.exec(hash)
  if (lists) return { page: 'lists', id: lists[1] && decodeURIComponent(lists[1]) }
  const files = /^#\/arquivos(?:\/(.+))?$/.exec(hash)
  if (files) return { page: 'files', id: files[1] && decodeURIComponent(files[1]) }
  if (hash === SHARE) return { page: 'share' }
  if (hash === panelHref('terminal')) return { page: 'panel', name: 'terminal' }
  if (hash === panelHref('preview')) return { page: 'panel', name: 'preview' }
  const routines = /^#\/rotinas(?:\/(.+))?$/.exec(hash)
  if (routines) return { page: 'routines', id: routines[1] && decodeURIComponent(routines[1]) }
  const flows = /^#\/fluxos(?:\/(.+))?$/.exec(hash)
  if (flows) return { page: 'flows', id: flows[1] && decodeURIComponent(flows[1]) }
  const own = /^#\/(agenda|email|paginas)(?:\/(.+))?$/.exec(hash)
  if (own) return { page: own[1] as 'agenda' | 'email' | 'paginas', id: own[2] && decodeURIComponent(own[2]) }
  const board = /^#\/quadro(?:\/([^/]+)(\/partes)?)?$/.exec(hash)
  if (board) return { page: 'board', id: board[1] && decodeURIComponent(board[1]), ...(board[2] && { parts: true }) }
  const automations = /^#\/automacoes(?:\/(.+))?$/.exec(hash)
  if (automations) return { page: 'automations', id: automations[1] && decodeURIComponent(automations[1]) }
  const skills = /^#\/skills(?:\/([^/]+)(?:\/(abrir|mudar))?)?$/.exec(hash)
  if (skills) {
    const [, id, mode] = skills
    return { page: 'skills', id: id && decodeURIComponent(id), mode: mode ? (mode === SKILL_MODES.open ? 'open' : 'change') : undefined }
  }
  const about = Object.entries(ABOUT_PARTS).find(([, href]) => href === hash)?.[0]
  if (about) return { page: 'about', part: about as AboutPart }
  const notes = /^#\/memoria\/notas\/(.+)$/.exec(hash)?.[1]
  if (notes) return { page: 'memory', notes: decodeURIComponent(notes) }
  const memory = /^#\/memoria(?:\/([^?]+))?(?:\?titulo=(.*))?$/.exec(hash)
  if (memory) {
    const [, page, title] = memory
    return { page: 'memory', id: page && decodeURIComponent(page), suggestedTitle: title && decodeURIComponent(title) }
  }
  const settings = /^#\/configuracoes(?:\/(.+))?$/.exec(hash)
  if (settings) {
    const group = SETTINGS_GROUPS.find((one) => one === settings[1])
    const section = SETTINGS_SECTIONS.find((one) => one === settings[1])
    const card = SETTINGS_CARDS.find((one) => one === settings[1])
    return { page: 'settings', ...(group && { group }), ...(section && { section }), ...(card && { card }) }
  }
  const agents = /^#\/agentes(?:\/([^/?]+)(\/feito)?)?(?:\?(?:nome=(.*)|parte=(\w+)))?$/.exec(hash)
  if (!agents) return { page: 'home' }
  const [, id, made, name, part] = agents
  const asked = { page: 'agents' as const, id: id && decodeURIComponent(id), suggestedName: name && decodeURIComponent(name), ...(part && { part }) }
  return made ? { ...asked, made: true } : asked
}

/** `crypto.randomUUID` only exists on HTTPS and localhost. */
export function newId(): string {
  return Array.from(crypto.getRandomValues(new Uint8Array(12)), (byte) => byte.toString(16).padStart(2, '0')).join('')
}
