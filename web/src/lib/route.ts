/** The addresses of the app, which live after the `#`. */

/** `id` is absent on the list of agents and `NEW_AGENT_ID` on the form of a new one. */
export type Route = { page: 'home' } | { page: 'conversation'; id: string } | { page: 'agents'; id?: string; suggestedName?: string }

export const NEW_CONVERSATION = '#/nova'
export const AGENTS = '#/agentes'
export const NEW_AGENT_ID = 'novo'

export const conversationHref = (id: string): string => `#/conversa/${encodeURIComponent(id)}`
export const agentHref = (id: string): string => `${AGENTS}/${encodeURIComponent(id)}`
/** The form of a new agent, with the name the person was looking for. */
export const newAgentHref = (name = ''): string => agentHref(NEW_AGENT_ID) + (name && `?nome=${encodeURIComponent(name)}`)

export function readRoute(hash: string): Route {
  const conversation = /^#\/conversa\/(.+)$/.exec(hash)?.[1]
  if (conversation) return { page: 'conversation', id: decodeURIComponent(conversation) }
  const agents = /^#\/agentes(?:\/([^?]+))?(?:\?nome=(.*))?$/.exec(hash)
  if (!agents) return { page: 'home' }
  const [, id, name] = agents
  return { page: 'agents', id: id && decodeURIComponent(id), suggestedName: name && decodeURIComponent(name) }
}

/** `crypto.randomUUID` only exists on HTTPS and localhost. */
export function newId(): string {
  return Array.from(crypto.getRandomValues(new Uint8Array(12)), (byte) => byte.toString(16).padStart(2, '0')).join('')
}
