import { createContext } from 'svelte'
import { MediaQuery, SvelteMap } from 'svelte/reactivity'
import { begin } from './begin'
import { ConversationView, type MessageView } from './conversation.svelte'
import type {
  Agent,
  Connection,
  DiffLine,
  Found,
  Link,
  Message,
  Question,
  Reason,
  Refused,
  ReplyTo,
  ServerEvent,
  Settings,
  SettingsQuestion,
  BrowserEvents,
  BrowserLine,
  OpenBrowser,
  TerminalEvents,
  TerminalLine,
  Workspace,
} from './protocol'
import { conversationHref, NEW_CONVERSATION, newId, panelHref, readRoute, type PanelName, type Route } from './route'
import { t } from './texts'

const BACK_STAYS_MS = 4000
const MARK_STAYS_MS = 2500
/** The id of whoever enters with the code of the server. */
const OWNER = 'owner'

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
  /** The dialog where a coordinator proposes a team. */
  assembling = $state(false)
  /** The panels beside the conversation. A phone gives each a screen of its own instead. */
  docked = $state<Record<PanelName, boolean>>({ terminal: false, preview: false })
  searching = $state(false)
  /** The token of the invitation this address brought, until it is used or put away. */
  invitation = $state<string>()
  /** A message to go to, once its conversation is on screen. */
  sought = $state.raw<Pick<Found, 'conversationId' | 'messageId'> | undefined>()
  /** The message just gone to, marked for a moment. */
  marked = $state<string>()
  /** Why the server did not take the new conversation, until another one is started. */
  createRefused = $state<Reason | undefined>()
  /** As the server last told them: asked for by the screens that need them. */
  settings = $state.raw<Settings | undefined>()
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

  #modes = $derived(new Map(this.workspace?.modes?.map((mode) => [mode.personId, mode])))
  /** How whoever is at this tab has the program. Absent while they chose nothing. */
  mode = $derived(this.#modes.get(this.workspace?.me?.id ?? OWNER))
  owns = $derived(this.workspace?.me === undefined)
  /** Who the simple screens talk to: the person's own assistant, or that of the owner. */
  assistant = $derived.by(() => {
    const id = this.mode?.assistantId ?? this.#modes.get(OWNER)?.assistantId
    return id === undefined ? undefined : this.#agents.get(id)
  })
  /**
   * The screens for daily life, unless this person asked to see everything. Who only takes part has them once there is
   * an assistant to talk to, as only the owner can make one.
   */
  simple = $derived(this.workspace !== undefined && !this.mode?.advanced && (this.owns || this.assistant !== undefined))
  /** On a wide screen, the address of the conversations, or that of home with everything shown, is the latest one. */
  currentId = $derived.by(() => {
    const { route } = this
    if (route.page === 'conversation' || route.page === 'browser') return route.id
    const latest = route.page === 'conversations' || (!this.simple && (route.page === 'home' || route.page === 'folder'))
    return latest && !narrow.current ? this.workspace?.conversations[0]?.id : undefined
  })
  current = $derived(this.currentId === undefined ? undefined : this.#conversations.get(this.currentId))
  requestsWaiting = $derived(this.workspace?.requests.length ?? 0)
  /** What the role lets show. The server is what refuses. */
  participates = $derived(this.workspace?.me?.role !== 'viewer')

  constructor(connection: Connection) {
    markVisited()
    this.#takeInvitation()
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

  /** The name of another person. Nothing for oneself, nor while only the owner ever entered. */
  otherPerson(by = OWNER): string | undefined {
    const known = this.workspace?.people
    if (!known || by === (this.workspace?.me?.id ?? OWNER)) return
    return known.find((one) => one.id === by)?.name || t.owner
  }

  /** Whether an agent is working in a conversation right now. */
  working(conversationId: string): boolean {
    const live = this.workspace?.live ?? []
    return live.some((one) => one.conversationId === conversationId && one.activity.state === 'working')
  }

  agentsOf(ids: string[]): Agent[] {
    return ids.map((id) => this.agent(id))
  }

  /** Out of the address at once, so that it stays in no history. */
  #takeInvitation(): boolean {
    const token = /^#invite=(.+)/.exec(location.hash)?.[1]
    if (!token) return false
    this.invitation = token
    this.#address = '#/'
    history.replaceState(VISITED, '', this.#address)
    return true
  }

  followRoute(): void {
    if (this.#takeInvitation()) return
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

  /** Asks for the settings, or changes one, and keeps how they stand after it. */
  async change(question: SettingsQuestion): Promise<void> {
    this.settings = await this.ask(question)
  }

  /** What a visible tab shows, so that no notice is sent about it. */
  watching(conversationId?: string): void {
    this.#connection.watching?.(conversationId)
  }

  showPanel(panel: PanelName): void {
    if (narrow.current) location.hash = panelHref(panel)
    else this.docked[panel] = true
  }

  /** Away from a panel: it closes, or on a phone the way back is taken. */
  leavePanel(panel: PanelName): void {
    if (narrow.current) history.back()
    else this.docked[panel] = false
  }

  browserLine(conversationId: string, events: BrowserEvents, open: OpenBrowser): BrowserLine {
    return this.#connection.browser(conversationId, events, open)
  }

  terminalLine(id: string, events: TerminalEvents): Promise<TerminalLine> {
    return this.#connection.terminal(id, events)
  }

  /** After the person entered. */
  reconnect(): void {
    this.#connection.reconnect?.()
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

  /** Closes the search and goes to what was found, in whichever project it is. */
  async goTo({ conversationId, projectId, messageId }: Found): Promise<void> {
    this.searching = false
    // A refusal is already logged by the connection, and there is nowhere to go.
    const there = await this.changeProject(projectId).then(
      () => true,
      () => false,
    )
    if (!there) return
    this.sought = { conversationId, messageId }
    location.hash = conversationHref(conversationId)
  }

  mark(messageId: string): void {
    this.marked = messageId
    setTimeout(() => {
      if (this.marked === messageId) this.marked = undefined
    }, MARK_STAYS_MS)
  }

  /** Shows what is already here at once; asks the server only the first time. */
  open(id: string): () => void {
    if (!this.#conversations.has(id)) this.#connection.open(id)
    return () => this.#conversations.get(id)?.trim()
  }

  /** Begins a conversation with what was typed, if there is a request and someone to do it. */
  startConversation(
    agentIds: string[],
    { projectId, files = [], folderId }: { projectId?: string; files?: File[]; folderId?: string } = {},
  ): boolean {
    const text = this.newRequest.trim()
    if (text === '' || agentIds.length === 0) return false
    // Sent before the conversation, so that it is created there. A refusal is already logged.
    if (projectId && projectId !== this.workspace?.project?.id) void this.ask({ type: 'project', projectId }).catch(() => {})
    const id = newId()
    const message = this.#written(text)
    this.createRefused = undefined
    this.#conversations.set(id, new ConversationView(begin(id, agentIds, message)))
    this.#connection.create(id, agentIds, message, files, folderId)
    this.newRequest = ''
    // Over the dialog, so that going back does not open it again.
    if (this.composing) location.replace(conversationHref(id))
    else location.hash = conversationHref(id)
    return true
  }

  /** Keeps a conversation in a folder, or without one leaves it loose. */
  moveConversation(conversationId: string, folderId?: string): void {
    // A refusal is already logged by the connection, and the conversation stays where it was.
    void this.ask({ type: 'moveConversation', conversationId, folderId }).catch(() => {})
  }

  /** `to` is who is answering now and is to be told at once; without it the message waits its turn. */
  send(conversation: ConversationView, text: string, to?: string): void {
    const message = this.#written(text)
    conversation.refused = undefined
    conversation.add(message)
    if (to === undefined) this.#connection.send(conversation.id, message)
    else this.#connection.steer(conversation.id, message, to)
  }

  #written(text: string): Message {
    const by = this.workspace?.me?.id
    return { id: newId(), at: Date.now(), text, ...(by && { by }) }
  }

  reassign(conversation: ConversationView, message: MessageView, agentId: string): void {
    this.#connection.reassign(conversation.id, message.id, agentId)
  }

  /** Lets the server prepare whoever `text` is going to be answered by. */
  typing(conversation: ConversationView, text: string): void {
    this.#connection.typing?.(conversation.id, text)
  }

  /** `until` is an older message that has to come along. */
  async loadOlder(conversation: ConversationView, until?: string): Promise<void> {
    const first = conversation.messages[0]
    if (!first || !conversation.hasOlder) return
    // A refusal is already logged by the connection, and there is nothing to add.
    const question = { type: 'older' as const, conversationId: conversation.id, before: first.id, until }
    const older = await this.ask(question).catch(() => undefined)
    // The conversation may have been trimmed or replaced while waiting.
    if (older && conversation.messages[0]?.id === first.id) conversation.addOlder(older.messages, older.hasOlder)
  }

  stop(conversationId: string, agentId: string): void {
    this.#connection.stop(conversationId, agentId)
  }

  resume(conversationId: string, agentId: string): void {
    this.#connection.resume(conversationId, agentId)
  }

  waitReset(conversationId: string, agentId: string): void {
    this.#connection.waitReset(conversationId, agentId)
  }

  rename(conversation: ConversationView, title: string): void {
    this.#connection.rename(conversation.id, title)
  }

  /** It leaves the screen when the server says it is gone, as it does in every other tab. */
  remove(conversation: ConversationView): void {
    this.#connection.remove(conversation.id)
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
    if (event.type === 'refused') {
      this.#giveBack(event)
      return
    }
    if (event.type === 'conversation') {
      const known = this.#conversations.get(event.conversation.id)
      if (known) known.replace(event.conversation)
      else this.#conversations.set(event.conversation.id, new ConversationView(event.conversation))
      return
    }

    if (event.type === 'removed') {
      this.#leave(event.conversationId)
      return
    }

    // A conversation never opened here has nothing on screen to update.
    const conversation = this.#conversations.get(event.conversationId)
    if (!conversation) return
    switch (event.type) {
      case 'title':
        conversation.title = event.title
        break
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
      case 'approval':
        conversation.message(event.messageId)?.putApproval(event.approval)
        break
      case 'marked':
        conversation.mark(event.messageId, event)
        break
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

  #leave(conversationId: string): void {
    this.#conversations.delete(conversationId)
    if (location.hash === conversationHref(conversationId)) location.replace('#/')
  }

  /** What was typed is never lost: it goes back to where it was typed. */
  #giveBack({ command, conversationId, message, reason }: Refused): void {
    if (command !== 'create') {
      this.#conversations.get(conversationId)?.giveBack(message, reason)
      return
    }
    this.#conversations.delete(conversationId)
    this.newRequest = message.text
    this.createRefused = reason
    // The address, and not the route: the refusal may arrive before the change of address is handled.
    if (location.hash !== conversationHref(conversationId)) return
    // The conversation on screen never existed: the dialog opens again over home, with what was typed.
    history.replaceState(VISITED, '', NEW_CONVERSATION)
    this.#openedHere = false
    this.#address = '#/'
    this.route = { page: 'home' }
    this.composing = true
  }
}

export const [useApp, provideApp] = createContext<App>()

/** Marks the entry of the history on screen, to tell a return to it from a new one. */
const VISITED = true
const markVisited = (): void => history.replaceState(VISITED, '')
