import { createContext } from 'svelte'
import { MediaQuery, SvelteMap } from 'svelte/reactivity'
import { begin } from './begin'
import { ConversationView } from './conversation.svelte'
import type { Agent, Answer, Connection, DiffLine, Link, Message, Question, ReplyTo, ServerEvent, Workspace } from './protocol'
import { conversationHref, NEW_CONVERSATION, newId, readRoute, type Route } from './route'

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
  /** The page on screen. The new conversation is a dialog over it, not a page. */
  route = $state.raw<Route>(readRoute(location.hash))
  composing = $state(location.hash === NEW_CONVERSATION)
  /** What was typed for a new conversation, kept when the dialog closes. */
  newRequest = $state('')
  openingFolder = $state(false)
  readonly canAttach: boolean

  #connection: Connection
  #conversations = new SvelteMap<string, ConversationView>()
  #agents = $derived(new Map(this.workspace?.agents.map((agent) => [agent.id, agent])))
  /** The address of the page on screen. */
  #address = location.hash === NEW_CONVERSATION ? '' : location.hash
  /** The dialog was opened from inside the app, so there is a page to go back to. */
  #openedHere = false
  /** Set by a screen with unsaved work. It asks the person, and calls `leave` if they give the work up. */
  #ask: ((leave: () => void) => void) | undefined

  /** On a wide screen, home is already the latest conversation. */
  currentId = $derived.by(() => {
    if (this.route.page === 'conversation') return this.route.id
    if (this.route.page === 'home' && !narrow.current) return this.workspace?.conversations[0]?.id
    return undefined
  })
  current = $derived(this.currentId === undefined ? undefined : this.#conversations.get(this.currentId))
  requestsWaiting = $derived(this.workspace?.conversations.reduce((sum, one) => sum + (one.waiting ?? 0), 0) ?? 0)

  constructor(connection: Connection) {
    markVisited()
    this.#connection = connection
    this.canAttach = connection.attach !== undefined
    connection.start((event) => this.#receive(event))
  }

  /** An id the workspace does not know yet gets a stand-in, so the rest of the page still shows. */
  agent(id: string): Agent {
    return (
      this.#agents.get(id) ?? { id, name: '?', role: '', engine: 'claude', model: '', shape: 'ring', color: 'violet', removed: true }
    )
  }

  agentsOf(ids: string[]): Agent[] {
    return ids.map((id) => this.agent(id))
  }

  followRoute(): void {
    const address = location.hash
    if (address === NEW_CONVERSATION) {
      markVisited()
      this.#openedHere = true
      this.composing = true
      return
    }
    this.composing = false
    if (this.#ask && address !== this.#address) {
      // The change of address already happened: it is undone, and done again if the person agrees.
      // A new entry in the history has no mark yet; one gone back or forward to has it.
      if (history.state === null) history.back()
      else history.pushState(VISITED, '', this.#address || '#/')
      this.#ask(() => {
        this.#ask = undefined
        location.hash = address
      })
      return
    }
    markVisited()
    this.#address = address
    this.route = readRoute(address)
  }

  /** Until released, leaving the page asks the person first. */
  holdLeaving(ask: (leave: () => void) => void): () => void {
    this.#ask = ask
    return () => {
      if (this.#ask === ask) this.#ask = undefined
    }
  }

  closeComposer(): void {
    if (this.#openedHere) history.back()
    else location.replace('#/')
  }

  ask<Q extends Question>(question: Q): Promise<ReplyTo<Q['type']>> {
    return this.#connection.ask(question)
  }

  /** A conversation belongs to its project, so it does not stay on screen under another one. */
  async changeProject(projectId: string): Promise<void> {
    if (projectId === this.workspace?.project?.id) return
    await this.ask({ type: 'project', projectId })
    if (this.route.page !== 'conversation') return
    // Changing the address would close the dialog, which stays open over the new project.
    if (this.composing) this.route = { page: 'home' }
    else location.replace('#/')
  }

  /** Shows what is already here at once; asks the server only the first time. */
  open(id: string): () => void {
    if (!this.#conversations.has(id)) this.#connection.open(id)
    return () => this.#conversations.get(id)?.trim()
  }

  /** Begins a conversation with what was typed, if there is a request and someone to do it. */
  startConversation(agentIds: string[], { projectId, files = [] }: { projectId?: string; files?: File[] } = {}): boolean {
    const text = this.newRequest.trim()
    if (text === '' || agentIds.length === 0) return false
    // Sent before the conversation, so that it is created there. A refusal is already logged.
    if (projectId && projectId !== this.workspace?.project?.id) void this.ask({ type: 'project', projectId }).catch(() => {})
    const id = newId()
    const message = personMessage(text)
    this.#conversations.set(id, new ConversationView(begin(id, agentIds, message)))
    this.#connection.create(id, agentIds, message, files)
    this.newRequest = ''
    // Over the dialog, so that going back does not open it again.
    if (this.composing) location.replace(conversationHref(id))
    else location.hash = conversationHref(id)
    return true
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
    const older = await this.ask({ type: 'older', conversationId: conversation.id, before: first.id }).catch(() => undefined)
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

  removeAttachment(conversation: ConversationView, id: string): void {
    this.#connection.removeAttachment?.(conversation.id, id)
  }

  async wholeFile(conversation: ConversationView, path: string): Promise<DiffLine[] | undefined> {
    // A refusal is already logged by the connection: the lines that changed stay.
    return this.#connection.wholeFile?.(conversation.id, path).catch(() => undefined)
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
      case 'upload':
        conversation.putUpload(event.upload)
        break
    }
  }
}

export const [useApp, provideApp] = createContext<App>()

/** Marks the entry of the history on screen, to tell a return to it from a new one. */
const VISITED = true
const markVisited = (): void => history.replaceState(VISITED, '')

function personMessage(text: string): Message {
  return { id: newId(), at: Date.now(), text }
}
