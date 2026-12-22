/** The addresses of the app, which live after the `#`. */

/** `id` is absent on the list of agents and `NEW_AGENT_ID` on the form of a new one. */
export type Route =
  | { page: 'home' }
  | { page: 'conversation'; id: string }
  /** The browser of a conversation. */
  | { page: 'browser'; id: string }
  | { page: 'agents'; id?: string; suggestedName?: string }
  /** `id` is absent on the list alone and `NEW_ROUTINE_ID` on the form of a new one. */
  | { page: 'routines'; id?: string }
  /** `id` is a page and `NEW_PAGE_ID` the form of a new one; `notes` is the agent whose notes are shown. */
  | { page: 'memory'; id?: string; notes?: string; suggestedTitle?: string }
  | { page: 'requests' }
  | { page: 'usage' }
  /** A screen of its own on a phone; elsewhere it is beside the conversation. */
  | { page: 'panel'; name: PanelName }
  /** The sections that do not fit in the bar of a phone. */
  | { page: 'more' }
  /** `group` is one screen on the phone, and the card to show on a wide one. */
  | { page: 'settings'; group?: SettingsGroup }

export const SETTINGS_GROUPS = ['modelos', 'limite', 'avisos', 'conectores', 'cofre', 'backup', 'acesso'] as const
export type SettingsGroup = (typeof SETTINGS_GROUPS)[number]

export const NEW_CONVERSATION = '#/nova'
export const AGENTS = '#/agentes'
export const NEW_AGENT_ID = 'novo'
/** In the place of the id of an agent: who can ask whom. */
export const CHART_ID = 'organograma'
export const ROUTINES = '#/rotinas'
export const NEW_ROUTINE_ID = 'nova'
export const MEMORY = '#/memoria'
export const NEW_PAGE_ID = 'nova'
export const REQUESTS = '#/pedidos'
export const SETTINGS = '#/configuracoes'
export const USAGE = '#/uso'
export const MORE = '#/mais'
export type PanelName = 'terminal' | 'preview'
export const panelHref = (name: PanelName) => `#/painel/${name}`

export const settingsHref = (group: SettingsGroup): string => `${SETTINGS}/${group}`
export const conversationHref = (id: string): string => `#/conversa/${encodeURIComponent(id)}`
export const browserHref = (id: string): string => `#/navegador/${encodeURIComponent(id)}`
export const routineHref = (id: string): string => `${ROUTINES}/${encodeURIComponent(id)}`
export const pageHref = (id: string): string => `${MEMORY}/${encodeURIComponent(id)}`
export const notesHref = (agentId: string): string => `${MEMORY}/notas/${encodeURIComponent(agentId)}`
/** The form of a new page, with the title a link was looking for. */
export const newPageHref = (title = ''): string => pageHref(NEW_PAGE_ID) + (title && `?titulo=${encodeURIComponent(title)}`)
export const agentHref = (id: string): string => `${AGENTS}/${encodeURIComponent(id)}`
export const CHART = agentHref(CHART_ID)
/** The form of a new agent, with the name the person was looking for. */
export const newAgentHref = (name = ''): string => agentHref(NEW_AGENT_ID) + (name && `?nome=${encodeURIComponent(name)}`)

export function readRoute(hash: string): Route {
  const conversation = /^#\/conversa\/(.+)$/.exec(hash)?.[1]
  if (conversation) return { page: 'conversation', id: decodeURIComponent(conversation) }
  const browser = /^#\/navegador\/(.+)$/.exec(hash)?.[1]
  if (browser) return { page: 'browser', id: decodeURIComponent(browser) }
  if (hash === REQUESTS) return { page: 'requests' }
  if (hash === USAGE) return { page: 'usage' }
  if (hash === MORE) return { page: 'more' }
  if (hash === panelHref('terminal')) return { page: 'panel', name: 'terminal' }
  if (hash === panelHref('preview')) return { page: 'panel', name: 'preview' }
  const routines = /^#\/rotinas(?:\/(.+))?$/.exec(hash)
  if (routines) return { page: 'routines', id: routines[1] && decodeURIComponent(routines[1]) }
  const notes = /^#\/memoria\/notas\/(.+)$/.exec(hash)?.[1]
  if (notes) return { page: 'memory', notes: decodeURIComponent(notes) }
  const memory = /^#\/memoria(?:\/([^?]+))?(?:\?titulo=(.*))?$/.exec(hash)
  if (memory) {
    const [, page, title] = memory
    return { page: 'memory', id: page && decodeURIComponent(page), suggestedTitle: title && decodeURIComponent(title) }
  }
  const settings = /^#\/configuracoes(?:\/(.+))?$/.exec(hash)
  if (settings) return { page: 'settings', group: SETTINGS_GROUPS.find((group) => group === settings[1]) }
  const agents = /^#\/agentes(?:\/([^?]+))?(?:\?nome=(.*))?$/.exec(hash)
  if (!agents) return { page: 'home' }
  const [, id, name] = agents
  return { page: 'agents', id: id && decodeURIComponent(id), suggestedName: name && decodeURIComponent(name) }
}

/** `crypto.randomUUID` only exists on HTTPS and localhost. */
export function newId(): string {
  return Array.from(crypto.getRandomValues(new Uint8Array(12)), (byte) => byte.toString(16).padStart(2, '0')).join('')
}
