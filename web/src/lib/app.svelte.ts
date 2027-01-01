import { createContext, untrack } from 'svelte'
import { MediaQuery, SvelteMap } from 'svelte/reactivity'
import type { CallSession } from '../calls/session.svelte'
import type { NotingSession } from '../noting/session.svelte'
import { outside } from './outside.svelte'
import type { Following } from './pieces'
import { choosable } from './agents'
import { begin } from './begin'
import { roughNow } from './clock.svelte'
import { ConversationView, type MessageView } from './conversation.svelte'
import type {
  Face,
  AccountLimit,
  Agent,
  Arrangeable,
  Arrangement,
  Background,
  BrowserEvents,
  BrowserLine,
  CallListener,
  Connection,
  ConversationSummary,
  DiffLine,
  Found,
  Item,
  SkillFile,
  Link,
  LinkQuality,
  MailDraft,
  Message,
  Move,
  OpenBrowser,
  Phone,
  Question,
  Reason,
  Refused,
  ReplyTo,
  ServerEvent,
  Settings,
  SettingsQuestion,
  Sign,
  Sound,
  TerminalEvents,
  TerminalLine,
  Workspace,
} from './protocol'
import { apps, menuOf, type AppKey } from './apps'
import { Newest } from './newest'
import { renewWhenQuiet } from './renew'
import { CHATS, composingIn, conversationHref, LIMITS, NEW_CONVERSATION, newId, panelHref, readRoute, SEARCH_MARK, type PanelName, type Route } from './route'
import { botState, type BotState } from './state'
import { keepWay, keptWay, opening } from './way'
import { watchLook, wear } from './preferences'
import { remembered } from './storage'
import { loadKept } from './loadKept'
import { t } from './texts'

const BACK_STAYS_MS = 4000
const MARK_STAYS_MS = 2500
/** The id of whoever enters with the code of the server. */
const OWNER = 'owner'
/** What goes with a message of the field: what it is about, and what it asks the bot to use. */
export type Asked = Pick<Message, 'quotes' | 'uses'>
/** A first message that did not come from the field: a recording written down, or what was shared. */
type Written = { conversationId?: string; messageId?: string; text: string }
/** When the person last looked at each bot, and when this device started to keep it. */
const SEEN = 'anarchy.seen'
/** The apps the person chose to keep in the bar, on this device. */
const BAR = 'anarchy.bar'

/** Below this, one screen at a time. */
export const narrow = new MediaQuery('width < 820px')
/** From here on, there is room for the column with what is happening now. */
export const wide = new MediaQuery('width >= 1180px')
/** Fingers instead of a mouse, so most likely a keyboard on the screen. */
export const touch = new MediaQuery('(pointer: coarse)')
/** Too low for everything said above the box, as on a small window or a page zoomed in. */
export const short = new MediaQuery('height < 600px')

export class App {
  workspace = $state.raw<Workspace | undefined>()
  link = $state.raw<Link>({ state: 'online' })
  /** True for a moment after the connection comes back. */
  justBack = $state(false)
  /** The page on screen. The new conversation is a dialog over it, not a page. */
  route = $state.raw<Route>(readRoute(location.hash))
  composing = $state(composingIn(location.hash) !== undefined)
  /** Who the dialog was opened to talk to. */
  composingWith = $state.raw(composingIn(location.hash)?.agentId)
  /** What was typed for a new conversation, kept when the dialog closes. */
  newRequest = $state('')
  openingFolder = $state(false)
  /** The dialog where a coordinator proposes a team. */
  assembling = $state(false)
  /** The group whose team is being linked to a system the person already uses. */
  linking = $state<string>()
  /** The panels beside the conversation. A phone gives each a screen of its own instead. */
  docked = $state<Record<PanelName, boolean>>({ terminal: false, preview: false })
  /** Open from the start where the address keeps its filters. */
  searching = $state(location.hash.includes(SEARCH_MARK))
  /** The conversation just put in the bin, which the notice can bring back. */
  binned = $state<string>()
  /** The quick note, asked from any page. */
  noting = $state(false)
  /** The window of the limits of the accounts. A phone gives them a screen of their own instead. */
  limitsShown = $state(false)
  /** As the server last told them: asked for by the ring and the window of limits. */
  limits = $state.raw<AccountLimit[] | undefined>()
  /** The token of the invitation this address brought, until it is used or put away. */
  invitation = $state<string>()
  /** The next field to be drawn takes the focus: the person was sent there to write. */
  wantsToWrite = false
  /** A message to go to, once its conversation is on screen. */
  sought = $state.raw<Pick<Found, 'conversationId' | 'messageId'> | undefined>()
  /** The bot whose details are open over the conversation. */
  details = $state<string | undefined>()
  /** The message just gone to, marked for a moment. */
  marked = $state<string>()
  /** Why the server did not take the new conversation, until another one is started. */
  createRefused = $state<Reason | undefined>()
  /** As the server last told them: asked for by the screens that need them. */
  settings = $state.raw<Settings | undefined>()
  readonly canAttach: boolean
  /** The call of this tab, while there is one. */
  call = $state.raw<CallSession | undefined>()
  /** The meeting this tab takes notes of, while there is one. */
  notetaking = $state.raw<NotingSession | undefined>()
  /** The call that rings for the person, and the one they have on whichever device. */
  phone = $state.raw<Phone>({})

  #connection: Connection
  #newestSettings = new Newest()
  #seen = readSeen()
  /** The conversation on screen in a visible tab. */
  #watched: string | undefined
  #conversations = new SvelteMap<string, ConversationView>()
  #agents = $derived(new Map(this.workspace?.agents.map((agent) => [agent.id, agent])))
  /** The address of the page on screen. */
  #address = composingIn(location.hash) ? '' : location.hash
  /** The dialog was opened from inside the app, so there is a page to go back to. */
  #openedHere = false
  /** Set by a screen with unsaved work. It asks the person, and calls `leave` if they give the work up. */
  #ask: ((leave: () => void) => void) | undefined

  /** On a wide screen, the page of conversations is already the latest one. */
  currentId = $derived.by(() => {
    // A guest is in their group, whatever the address says.
    if (this.workspace?.me?.role === 'guest') return this.workspace.conversations[0]?.id
    const { page } = this.route
    if (page === 'conversation' || page === 'browser' || page === 'call' || page === 'pins' || page === 'meeting') return this.route.id
    const latest = this.route.page === 'chats' || this.route.page === 'folder'
    if (latest && !narrow.current) return this.workspace?.conversations[0]?.id
    return undefined
  })
  current = $derived(this.currentId === undefined ? undefined : this.#conversations.get(this.currentId))
  requestsWaiting = $derived(this.workspace?.requests.length ?? 0)
  /** Someone from outside, who reads and writes in one group and does nothing else in it. */
  guest = $derived(this.workspace?.me?.role === 'guest')
  /** What the role lets show. The server is what refuses. */
  participates = $derived(this.workspace?.me?.role !== 'viewer' && !this.guest)
  /** Absent where the server cannot hear and speak. */
  voice = $derived(this.workspace?.voice)
  owns = $derived(this.workspace?.me === undefined)
  /** Takes care of the people and of how the bots work, as the owner does. */
  manages = $derived(this.owns || this.workspace?.me?.role === 'admin')
  /** Whose words are written and kept here. */
  person = $derived(this.workspace?.me?.id ?? OWNER)
  /** There is e-mail this person did not see. */
  newMail = $derived(this.workspace?.mailNew?.includes(this.person) ?? false)
  #mode = $derived(this.workspace?.modes?.find((one) => one.personId === this.person))
  /** This person asked to see everything the program has. */
  advanced = $derived(this.#mode?.advanced ?? false)
  /** Who the person talks to first. */
  assistantId = $derived(this.#mode?.assistantId)
  /** The person left their first bot for later. */
  botLater = $derived(this.#mode?.later === true)
  /** What the person likes to be called, or else the name they entered with. */
  myName = $derived(this.#mode?.callsMe || this.faceOf()?.name || '')
  /** Grows when what is known of being away changed, for whoever shows it to ask again. */
  awayRev = $state(0)
  /** The order this person gave to their bots, groups and apps, as the server keeps it. */
  order = $state.raw<Arrangement>({ bots: [], groups: [], apps: [], way: keptWay() })
  /** The list of the keys, asked from any page. */
  keysShown = $state(false)
  /** Files let go over a bot, for the field that is about to open with it. */
  dropped = $state.raw<{ botId: string; conversationId?: string; files: File[] }>()
  /** What this person chose for the background of their menu, once the server told it. */
  background = $state.raw<Background | undefined>()
  /** The menu as last seen on this device, so that it is drawn in place before the server says. */
  bar = $state.raw<string[] | undefined>(readBar())
  /** What this person has linked: the apps that need it are in the bar only then. */
  linked = $derived.by(() => {
    const me = this.person
    return { calendar: this.workspace?.calendarOf?.includes(me) ?? false, mail: this.workspace?.mailOf?.includes(me) ?? false }
  })

  constructor(connection: Connection) {
    markVisited()
    this.#takeInvitation()
    this.#seek(this.route)
    this.#connection = connection
    this.canAttach = connection.attach !== undefined
    connection.start((event) => this.#receive(event))
    watchLook((look) => connection.device?.({ ...look, menu: menuOf(this.bar) }))
  }

  /** An id the workspace does not know yet gets a stand-in, so the rest of the page still shows. */
  agent(id: string): Agent {
    return (
      this.#agents.get(id) ?? { id, name: '?', role: '', engine: 'claude', model: '', shape: 'shield', color: 'violet', removed: true }
    )
  }

  /** How someone who is in is drawn: without one, who looks. */
  faceOf(person = this.person): Face | undefined {
    return this.workspace?.faces?.find((one) => one.id === person)
  }

  /** Where the photo of someone is shown from, when they gave one. */
  faceAddress({ id, photo }: Face): string | undefined {
    return photo === undefined ? undefined : this.#connection.faceAddress?.(id, photo)
  }

  /** Where the picture of a group is shown from, once it has one. */
  groupPhotoAddress(conversationId: string, taken: number | undefined): string | undefined {
    return taken === undefined ? undefined : this.#connection.groupPhotoAddress?.(conversationId, taken)
  }

  /** The name of another person. Nothing for oneself, nor while only the owner ever entered. */
  otherPerson(by = OWNER): string | undefined {
    const known = this.workspace?.people
    if (!known || by === this.person) return
    return known.find((one) => one.id === by)?.name || t.owner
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
    const composing = composingIn(address)
    if (composing) {
      markVisited()
      this.#openedHere = true
      this.composingWith = composing.agentId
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
    this.details = undefined
    this.route = readRoute(address)
    this.#seek(this.route)
    // Opening it is reading it. Marked while open, it stays marked until opened again.
    const { route } = this
    if (route.page === 'conversation' && this.order.unread?.includes(route.id)) void this.arrange('unread', route.id, { pinned: false })
  }

  /** A link to a message leads to its conversation, where the message is then looked for. */
  #seek(route: Route): void {
    if (route.page === 'conversation' && route.messageId) this.sought = { conversationId: route.id, messageId: route.messageId }
  }

  /** The message looked for was gone to, or is not there: the address is the one of the conversation again. */
  reached(): void {
    this.sought = undefined
    if (this.route.page === 'conversation' && this.route.messageId) location.replace(conversationHref(this.route.id))
  }

  /** A refusal is already logged by the connection, and everything stays where it was. */
  async arrange(kind: Arrangeable, id: string, move: Move): Promise<void> {
    // The menu is moved on the server, which has to hold it first.
    if (kind === 'app' && this.order.apps.length === 0) this.#startMenu()
    await this.ask({ type: 'arrange', kind, id, ...move }).catch(() => {})
  }

  /** Puts an app in the menu, where the list of all has it, or takes it out. */
  putInMenu(key: AppKey, inIt: boolean): void {
    const place = (one: string) => apps.findIndex((app) => app.key === one)
    const before = menuOf(this.bar).find((one) => place(one) > place(key))
    void this.arrange('app', key, { pinned: inIt, before })
  }

  #startMenu(): void {
    void this.ask({ type: 'startMenu', keys: menuOf(this.bar) }).catch(() => {})
  }

  /** What loading the page again would throw away or cut short, apart from what the screen shows. */
  #wouldLose(): boolean {
    return (
      this.call !== undefined ||
      this.notetaking !== undefined ||
      this.#ask !== undefined ||
      this.newRequest !== '' ||
      this.#connection.settled?.() === false ||
      [...this.#conversations.values()].some((one) => one.draft !== '' || one.quoting.length > 0) ||
      (this.current?.activities.some((one) => one.state === 'working' || one.state === 'queued') ?? false)
    )
  }

  #arranged(order: Arrangement): void {
    // A device that never heard of this person enters where they chose to, if nobody went anywhere yet.
    const first = keptWay() === undefined && location.hash === '' ? opening(order.way) : undefined
    keepWay(order.way)
    if (first) location.replace(first)
    this.order = order
    if (order.apps.length > 0) {
      this.bar = order.apps
      remembered.write(BAR, JSON.stringify(order.apps))
    } else if (this.bar) {
      // What the person had chosen on this device, before the choice was kept for them.
      this.#startMenu()
    }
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

  linkQuality(): LinkQuality | undefined {
    return this.#connection.linkQuality?.()
  }

  /** Asks for the settings, or changes one, and keeps how they stand after it. */
  async change(question: SettingsQuestion): Promise<void> {
    const settings = await this.#newestSettings.answer(this.ask(question), question.type === 'settings')
    if (settings) this.settings = settings
  }

  async askLimits(): Promise<void> {
    this.limits = await this.ask({ type: 'accountLimits' })
  }

  showLimits(): void {
    if (narrow.current) location.hash = LIMITS
    else this.limitsShown = true
  }

  /** Whom the person is writing to: who is called, or who answered last, or the first there. */
  listeningTo = $derived.by(() => {
    const conversation = this.current
    if (!conversation?.draft.trim()) return
    const called = conversation.agentIds.find((id) => conversation.draft.includes(`@${this.agent(id).name}`))
    return called ?? conversation.messages.findLast((message) => message.agentId)?.agentId ?? conversation.agentIds[0]
  })

  stateOf(agentId: string): BotState {
    if (!this.workspace) return 'resting'
    return botState(this.workspace, agentId, {
      listening: this.listeningTo === agentId,
      main: this.assistantId === agentId,
      seenAt: this.#seen.agents.get(agentId) ?? this.#seen.since,
      now: roughNow(),
    })
  }

  /** What was on screen until now, and what is from now on, was seen. */
  #see(conversationId?: string): void {
    const conversation = this.workspace?.conversations.find((one) => one.id === conversationId)
    if (!conversation) return
    for (const agentId of conversation.agentIds) this.#seen.agents.set(agentId, Date.now())
    this.#seen.conversations.set(conversation.id, Date.now())
    keepSeen(this.#seen)
  }

  /** Something happened in it since this device last showed it, or the person marked it unread. */
  hasNews({ id, updatedAt = 0 }: ConversationSummary): boolean {
    return (this.order.unread?.includes(id) ?? false) || updatedAt > (this.#seen.conversations.get(id) ?? this.#seen.since)
  }

  /** Keeps the person's photo for the background. Absent where the server cannot. */
  keepPhoto(photo: Blob, color: string): Promise<void> | undefined {
    return this.#connection.keepPhoto?.(photo, color)
  }

  /** Where the photo kept at `taken` is shown from. */
  photoAddress(taken: number): string | undefined {
    return this.#connection.photoAddress?.(taken)
  }

  /** What a visible tab shows, so that no notice is sent about it. `here: false` when it goes out of sight. */
  watching(conversationId?: string, here?: boolean): void {
    untrack(() => {
      this.#see(this.#watched)
      this.#see(conversationId)
    })
    this.#watched = conversationId
    this.#connection.watching?.(conversationId, here)
  }

  /** The tab in sight was just touched, so the phone may wait a little before it rings. */
  touched(): void {
    this.#connection.watching?.(this.#watched, true)
  }

  /** How many wait for the person: their requests, and the answers not looked at yet. `shown` is on screen. */
  waitingFor(shown?: string): number {
    const requests = this.workspace?.requests ?? []
    const asking = new Set(requests.map((one) => one.conversationId))
    const unread = this.workspace?.conversations.filter((one) => one.id !== shown && !asking.has(one.id) && this.hasNews(one))
    return requests.length + (unread?.length ?? 0)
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

  onCall(listener?: CallListener): void {
    this.#connection.onCall?.(listener)
  }

  callSound(samples: ArrayBuffer): void {
    this.#connection.callSound?.(samples)
  }

  /** A JPEG of what the person shows in the call; an empty one ends the showing. */
  callPicture(jpeg: Uint8Array): void {
    this.#connection.callPicture?.(jpeg)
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
    else location.replace(CHATS)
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
    const clear = () => {
      if (this.marked === messageId) this.marked = undefined
    }
    // The time counts from the frame that shows it: putting a long conversation on screen may take a while.
    requestAnimationFrame(() => setTimeout(clear, MARK_STAYS_MS))
  }

  /** Shows what is already here at once; asks the server only the first time. */
  open(id: string): () => void {
    if (!this.#conversations.has(id)) this.#connection.open(id)
    return () => this.#conversations.get(id)?.trim()
  }

  /** Begins a conversation with what was typed, if there is a request and someone to do it. */
  startConversation(
    agentIds: string[],
    {
      projectId,
      files = [],
      folderId,
      written,
    }: { projectId?: string; files?: File[]; folderId?: string; written?: Written } = {},
  ): boolean {
    const text = written?.text ?? this.newRequest.trim()
    if (text === '' || agentIds.length === 0) return false
    // Sent before the conversation, so that it is created there. A refusal is already logged.
    if (projectId && projectId !== this.workspace?.project?.id) void this.ask({ type: 'project', projectId }).catch(() => {})
    const id = written?.conversationId ?? newId()
    const message = this.#written(text, written?.messageId)
    this.createRefused = undefined
    const view = new ConversationView(begin(id, agentIds, message))
    this.#conversations.set(id, view)
    this.#expect(view, message)
    this.#connection.create(id, agentIds, message, files, folderId)
    if (files.length === 0) this.#outgoing(id, message, true)
    if (!written) this.newRequest = ''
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
  send(conversation: ConversationView, text: string, to?: string, id?: string, asked?: Asked): void {
    const message = this.#written(text, id, asked)
    const first = unsent(conversation)
    conversation.add(message)
    this.#outgoing(conversation.id, message)
    if (to !== undefined && !first) return this.#connection.steer(conversation.id, message, to)
    this.#expect(conversation, message)
    if (first) this.#connection.create(conversation.id, conversation.agentIds, message, [], undefined, true)
    else this.#connection.send(conversation.id, message)
  }

  #outgoing(conversationId: string, message: Message, begins?: true): void {
    const view = this.#conversations.get(conversationId)
    void loadKept().then((kept) => kept.sending(view, conversationId, this.person, message, begins))
  }

  /**
   * Shows the answer as begun where that is certain: one bot is called, or there is only one, and
   * it has nothing else to do. Where the server still chooses, or the turn waits, it says so itself.
   */
  #expect(conversation: ConversationView, { id, text }: Message): void {
    const called = choosable(this.workspace?.agents ?? []).filter((agent) => text.includes(`@${agent.name}`))
    const answering = called.length > 0 ? called.map((agent) => agent.id) : conversation.agentIds
    const [only, second] = answering
    if (only === undefined || second !== undefined || this.link.state !== 'online') return
    const busy =
      conversation.activities.some((one) => one.state === 'working' || one.state === 'waiting' || one.state === 'queued') ||
      this.workspace?.live.some((one) => one.activity.agentId === only && one.activity.state === 'working')
    if (!busy) conversation.expect(only, id)
  }

  /** Opens a conversation that keeps nothing. The server only hears of it with its first message. */
  startUnkept(agentId: string): void {
    const id = newId()
    this.#conversations.set(id, new ConversationView({ id, title: '', agentIds: [agentId], messages: [], hasOlder: false, activities: [] }))
    location.hash = conversationHref(id)
  }

  /** Ends one that keeps nothing, and all that was said in it goes. */
  endUnkept(conversation: ConversationView): void {
    if (unsent(conversation)) this.#leave(conversation.id)
    else this.#connection.remove(conversation.id)
  }

  /** Keeps a file as a document of the person. */
  keepFile(file: File, following?: Following): Promise<Item> {
    return this.#connection.keepFile(file, following)
  }

  keepSkillFile(file: File): Promise<SkillFile> {
    return this.#connection.keepSkillFile(file)
  }

  attachToMail(draft: string, file: File): Promise<MailDraft> {
    return this.#connection.attachToMail(draft, file)
  }

  cancelUpload(id: number): void {
    this.#connection.cancelUpload?.(id)
  }

  #written(text: string, id = newId(), { quotes, uses }: Asked = {}): Message {
    const by = this.workspace?.me?.id
    return { id, at: Date.now(), text, ...(by && { by }), ...(quotes?.length && { quotes }), ...(uses?.length && { uses }) }
  }

  /** The bot stops and is told this in the place of what it was doing. */
  stopAndSend(conversation: ConversationView, text: string, agentId: string, asked?: Asked): void {
    const message = this.#written(text, undefined, asked)
    conversation.add(message)
    this.#outgoing(conversation.id, message)
    this.#connection.stopAndSend(conversation.id, message, agentId)
  }

  /** The sign this person gave an answer. */
  signOf(message: MessageView): Sign | undefined {
    const me = this.person
    return message.reactions.find((one) => (one.by ?? OWNER) === me)?.sign
  }

  /** The same sign again takes it back. `yes` is what a 👍 on a plain question is sent as. */
  react(conversation: ConversationView, message: MessageView, sign: Sign, yes: string): void {
    const given = this.signOf(message) === sign ? undefined : sign
    const say = given === '👍' ? { id: newId(), text: yes } : undefined
    this.#connection.react(conversation.id, message.id, given, say)
  }

  notePiece(id: string, number: number, sound: Blob): Promise<number> {
    return this.#connection.notePiece!(id, number, sound)
  }

  /** What was said, written down and not kept. */
  async dictate(recording: File): Promise<string> {
    return (await this.#connection.hear?.(recording)) ?? ''
  }

  /**
   * Sends a recording as a message: kept, written down, and its words sent. `to` is the
   * conversation, or the bot a new one is with. `false` when nothing was understood.
   */
  async sendRecording(recording: File, to: ConversationView | string, answering?: string): Promise<boolean> {
    const conversationId = typeof to === 'string' ? newId() : to.id
    const messageId = newId()
    const text = (await this.#connection.hear?.(recording, { conversationId, messageId }))?.trim()
    if (!text) return false
    if (typeof to === 'string') this.startConversation([to], { written: { conversationId, messageId, text } })
    else {
      this.send(to, text, answering, messageId, { quotes: to.quoting, uses: to.using })
      to.quoting = []
      to.using = []
    }
    return true
  }

  sound(of: Sound, signal: AbortSignal): Promise<ReadableStream<Uint8Array>> {
    return this.#connection.sound!(of, signal)
  }

  /** Says something with files in a conversation that need not be on screen, and goes to it. */
  sendTo(conversationId: string, text: string, files: File[]): void {
    this.#connection.attach?.(conversationId, files)
    const message = this.#written(text)
    const known = this.#conversations.get(conversationId)
    known?.add(message)
    if (known) this.#expect(known, message)
    if (files.length === 0) this.#outgoing(conversationId, message)
    this.#connection.send(conversationId, message)
    location.hash = conversationHref(conversationId)
  }

  /** Says something in a conversation from another screen, whether or not it was opened here. */
  say(conversationId: string, text: string): void {
    const known = this.#conversations.get(conversationId)
    if (known) return this.send(known, text)
    const message = this.#written(text)
    this.#outgoing(conversationId, message)
    this.#connection.send(conversationId, message)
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
    // An empty one is not kept.
    if (conversation.messages.length > 0) this.binned = conversation.id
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
      const first = !this.workspace
      // One on screen whose place in a long list was still to come is seen once it does.
      const unlisted = !first && !this.workspace!.conversations.some((one) => one.id === this.#watched)
      this.workspace = event.workspace
      if (unlisted) untrack(() => this.#see(this.#watched))
      outside.loads = event.workspace.loadsOutside === true
      if (first) void loadKept().then((kept) => (this.newRequest ||= kept.takeUnstarted(this.person) ?? ''))
      return
    }
    if (event.type === 'appearance') return wear(event)
    if (event.type === 'arranged') return this.#arranged(event.order)
    if (event.type === 'looked') return this.#see(event.conversationId)
    if (event.type === 'background') {
      this.background = event.background
      return
    }
    if (event.type === 'phone') {
      this.phone = event.phone
      return
    }
    if (event.type === 'link') {
      const back = event.link.state === 'online' && this.link.state === 'offline'
      this.link = event.link
      if (event.link.state === 'online' && event.link.renew !== undefined) renewWhenQuiet(event.link.renew, () => this.#wouldLose())
      this.justBack = back
      if (event.link.state === 'signedOut') void loadKept().then((kept) => kept.forgetAll())
      if (back) {
        setTimeout(() => (this.justBack = false), BACK_STAYS_MS)
        void this.call?.back()
      } else if (event.link.state === 'offline') {
        // What rings or goes on elsewhere is told again by the server, if it still does.
        this.phone = {}
        this.call?.fell()
      }
      return
    }
    if (event.type === 'refused') {
      this.#giveBack(event)
      return
    }
    if (event.type === 'conversation') {
      const known = this.#conversations.get(event.conversation.id)
      const view = known ?? new ConversationView(event.conversation)
      if (known) known.replace(event.conversation)
      else this.#conversations.set(view.id, view)
      void loadKept().then((kept) => kept.bringBack(view, this.person, !known))
      return
    }

    if (event.type === 'removed') {
      void loadKept().then((kept) => kept.forget(event.conversationId))
      this.#leave(event.conversationId)
      return
    }

    if (event.type === 'away') {
      this.awayRev++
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
      case 'adjusted':
        conversation.message(event.messageId)?.putAdjustment(event.adjustment)
        break
      case 'sourced': {
        const message = conversation.message(event.messageId)
        if (message) message.sourced = true
        break
      }
      case 'marked':
        conversation.mark(event.messageId, event)
        break
      case 'closed':
        conversation.close(event.messageId, event)
        break
      case 'reacted': {
        const message = conversation.message(event.messageId)
        if (message) message.reactions = event.reactions
        break
      }
      case 'modelChanges':
        conversation.beside = { ...conversation.beside, modelChanges: event.modelChanges }
        break
      case 'trips':
        conversation.beside = { ...conversation.beside, trips: event.trips }
        break
      case 'gone':
        conversation.remove(event.messageId)
        break
      case 'offer':
        if (event.state !== 'open') {
          conversation.beside = { ...conversation.beside, offer: undefined }
          if (event.state === 'separated') conversation.remove(event.messageId)
        } else if ((event.by ?? OWNER) === this.person) {
          conversation.beside = { ...conversation.beside, offer: event.messageId }
          // Nobody answers it yet.
          conversation.expected = undefined
        }
        break
      case 'serviceOffers':
        if (event.personId === this.person) conversation.beside = { ...conversation.beside, serviceOffers: event.offers }
        break
      case 'activities':
        conversation.setActivities(event.activities)
        conversation.waiting = event.waiting ?? []
        break
      case 'reworded':
        conversation.message(event.messageId)?.reword(event.text)
        break
      case 'carded': {
        const message = conversation.message(event.messageId)
        if (message) message.card = event.card
        break
      }
      case 'voted':
        conversation.voted++
        break
      case 'noted':
        conversation.noted++
        break
      case 'favourites':
        conversation.favourites = event.messageIds
        break
      case 'scheduled':
        conversation.scheduled = event.scheduled
        break
      case 'apart':
        conversation.apart = event.answers
        break
      case 'missed':
        conversation.missed = event.missed
        break
      case 'changes':
        conversation.changes = event.changes
        break
      case 'attachments':
        conversation.attachments = event.attachments
        break
      case 'calls':
        conversation.calls = event.calls
        break
      case 'pins':
        conversation.pins = event.messageIds
        break
      case 'meetings':
        conversation.meetings = event.meetings
        break
      case 'upload':
        conversation.putUpload(event.upload)
        break
    }
  }

  #leave(conversationId: string): void {
    this.#conversations.delete(conversationId)
    if (location.hash === conversationHref(conversationId)) location.replace(CHATS)
  }

  /** What was typed is never lost: it stays where it was said, or goes back to where it was typed. */
  #giveBack({ command, conversationId, message, reason }: Refused): void {
    // One that keeps nothing stays on screen: what was typed never moves into one that is kept.
    if (command !== 'create' || this.#conversations.get(conversationId)?.title === '') {
      const view = this.#conversations.get(conversationId)
      void loadKept().then((kept) => kept.refused(view, message, reason))
      return
    }
    void loadKept().then((kept) => kept.forgetSent(message.id))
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

/** Only one that keeps nothing has no title, and before its first message the server does not know it. */
export const unsent = ({ title, messages }: ConversationView): boolean => title === '' && messages.length === 0

function readBar(): string[] | undefined {
  try {
    const kept = JSON.parse(remembered.read(BAR) ?? 'null') as unknown
    return Array.isArray(kept) ? kept.filter((one) => typeof one === 'string') : undefined
  } catch {
    return undefined
  }
}

function readSeen() {
  let since = Date.now()
  let agents: [string, number][] = []
  let conversations: [string, number][] = []
  try {
    const kept = JSON.parse(remembered.read(SEEN) ?? 'null') as { since: number; agents: [string, number][]; conversations?: [string, number][] } | null
    if (kept) ({ since, agents, conversations = [] } = kept)
  } catch {
    // What was kept cannot be read: it starts again.
  }
  const seen = { since, agents: new SvelteMap(agents), conversations: new SvelteMap(conversations) }
  keepSeen(seen)
  return seen
}

function keepSeen({ since, agents, conversations }: { since: number; agents: Map<string, number>; conversations: Map<string, number> }): void {
  remembered.write(SEEN, JSON.stringify({ since, agents: [...agents], conversations: [...conversations] }))
}

export const [useApp, provideApp] = createContext<App>()

/** Marks the entry of the history on screen, to tell a return to it from a new one. */
const VISITED = true
const markVisited = (): void => history.replaceState(VISITED, '')
