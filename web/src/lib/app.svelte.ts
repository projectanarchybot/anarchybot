import { createContext } from 'svelte'
import { MediaQuery, SvelteMap } from 'svelte/reactivity'
import { begin } from './begin'
import { ConversationView } from './conversation.svelte'
import type { Agent, Answer, Connection, DiffLine, Link, Message, ServerEvent, Workspace } from './protocol'

export type Route = { page: 'home' } | { page: 'new' } | { page: 'conversation'; id: string }

const BACK_STAYS_MS = 4000

/** Below this, one screen at a time. */
export const narrow = new MediaQuery('width < 820px')
/** From here on, there is room for the column with what is happening now. */
export const wide = new MediaQuery('width >= 1180px')
/** Fingers instead of a mouse, so most likely a keyboard on the screen. */
export const touch = new MediaQuery('(pointer: coarse)')

export class App {
  workspace = $state.raw<Workspace | undefined>()
  link = $state.raw<Link>({ state: 'online' })
  /** True for a moment after the connection comes back. */
  justBack = $state(false)
  route = $state.raw<Route>(readRoute(location.hash))
  readonly canAttach: boolean

  #connection: Connection
  #conversations = new SvelteMap<string, ConversationView>()
  #agents = $derived(new Map(this.workspace?.agents.map((agent) => [agent.id, agent])))

  /** On a wide screen, home is already the latest conversation. */
  currentId = $derived.by(() => {
    if (this.route.page === 'conversation') return this.route.id
    if (this.route.page === 'home' && !narrow.current) return this.workspace?.conversations[0]?.id
    return undefined
  })
  current = $derived(this.currentId === undefined ? undefined : this.#conversations.get(this.currentId))
  requestsWaiting = $derived(this.workspace?.conversations.reduce((sum, one) => sum + (one.waiting ?? 0), 0) ?? 0)

  constructor(connection: Connection) {
    this.#connection = connection
    this.canAttach = connection.attach !== undefined
    connection.start((event) => this.#receive(event))
  }

  /** An id the workspace does not know yet gets a stand-in, so the rest of the page still shows. */
  agent(id: string): Agent {
    return this.#agents.get(id) ?? { id, name: '?', role: '', engine: 'claude', shape: 'ring', color: 'violet', removed: true }
  }

  agentsOf(ids: string[]): Agent[] {
    return ids.map((id) => this.agent(id))
  }

  followRoute(): void {
    this.route = readRoute(location.hash)
  }

  /** Shows what is already here at once; asks the server only the first time. */
  open(id: string): () => void {
    if (!this.#conversations.has(id)) this.#connection.open(id)
    return () => this.#conversations.get(id)?.trim()
  }

  create(agentIds: string[], text: string): void {
    const id = newId()
    const message = personMessage(text)
    this.#conversations.set(id, new ConversationView(begin(id, agentIds, message)))
    this.#connection.create(id, agentIds, message)
    location.hash = conversationHref(id)
  }

  send(conversation: ConversationView, text: string): void {
    const message = personMessage(text)
    conversation.add(message)
    this.#connection.send(conversation.id, message)
  }

  async loadOlder(conversation: ConversationView): Promise<void> {
    const first = conversation.messages[0]
    if (!first || !conversation.hasOlder) return
    // A refusal is already logged by the connection, and there is nothing to add.
    const older = await this.#connection.older(conversation.id, first.id).catch(() => undefined)
    // The conversation may have been trimmed or replaced while waiting.
    if (older && conversation.messages[0]?.id === first.id) conversation.addOlder(older.messages, older.hasOlder)
  }

  answer(conversation: ConversationView, messageId: string, answer: Answer): void {
    this.#connection.answer?.(conversation.id, messageId, answer)
  }

  stop(conversationId: string, agentId: string): void {
    this.#connection.stop(conversationId, agentId)
  }

  resume(conversationId: string, agentId: string): void {
    this.#connection.resume(conversationId, agentId)
  }

  attach(conversation: ConversationView, files: File[]): void {
    this.#connection.attach?.(conversation.id, files)
  }

  async wholeFile(conversation: ConversationView, path: string): Promise<DiffLine[] | undefined> {
    return this.#connection.wholeFile?.(conversation.id, path)
  }

  #receive(event: ServerEvent): void {
    if (event.type === 'workspace') {
      this.workspace = event.workspace
      return
    }
    if (event.type === 'link') {
      const back = event.link.state === 'online' && this.link.state === 'offline'
      this.link = event.link
      this.justBack = back
      if (back) setTimeout(() => (this.justBack = false), BACK_STAYS_MS)
      return
    }
    if (event.type === 'conversation') {
      const known = this.#conversations.get(event.conversation.id)
      if (known) known.replace(event.conversation)
      else this.#conversations.set(event.conversation.id, new ConversationView(event.conversation))
      return
    }

    // A conversation never opened here has nothing on screen to update.
    const conversation = this.#conversations.get(event.conversationId)
    if (!conversation) return
    switch (event.type) {
      case 'team':
        conversation.agentIds = event.agentIds
        break
      case 'message':
        conversation.add(event.message)
        break
      case 'text':
        conversation.message(event.messageId)?.write(event.text)
        break
      case 'step':
        conversation.message(event.messageId)?.putStep(event.step)
        break
      case 'approval': {
        const message = conversation.message(event.messageId)
        if (message) {
          message.approval = event.approval
          message.answer = undefined
        }
        break
      }
      case 'answered': {
        const message = conversation.message(event.messageId)
        if (message) message.answer = event.answer
        break
      }
      case 'closed':
        conversation.close(event.messageId)
        break
      case 'activities':
        conversation.setActivities(event.activities)
        break
      case 'changes':
        conversation.changes = event.changes
        break
      case 'attachments':
        conversation.attachments = event.attachments
        break
    }
  }
}

export const [useApp, provideApp] = createContext<App>()

export const conversationHref = (id: string): string => `#/conversa/${encodeURIComponent(id)}`

function readRoute(hash: string): Route {
  if (hash === '#/nova') return { page: 'new' }
  const id = /^#\/conversa\/(.+)$/.exec(hash)?.[1]
  return id ? { page: 'conversation', id: decodeURIComponent(id) } : { page: 'home' }
}

function personMessage(text: string): Message {
  return { id: newId(), at: Date.now(), text }
}

/** `crypto.randomUUID` only exists on HTTPS and localhost. */
function newId(): string {
  return Array.from(crypto.getRandomValues(new Uint8Array(12)), (byte) => byte.toString(16).padStart(2, '0')).join('')
}
