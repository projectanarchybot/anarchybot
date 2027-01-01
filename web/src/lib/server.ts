import {
  CONTRACT,
  LEAST_CONTRACT,
  Refusal,
  type Command,
  type Connection,
  type Me,
  type DiffLine,
  LARGEST_FILE,
  type MailDraft,
  type Message,
  type NewMessage,
  type Sign,
  type Item,
  type Order,
  type Question,
  type Reason,
  type ReplyTo,
  type ServerEvent,
  type SkillFile,
  type ServerFrame,
  type TabFrame,
  type BrowserEvents,
  type CallListener,
  MICROPHONE_FRAME,
  PICTURE_FRAME,
  SPEECH_FRAME,
  type BrowserLine,
  type OpenBrowser,
  type TerminalEvents,
  type TerminalLine,
  type Upload,
  type Keep,
  type Sound,
  type Look,
  type Door,
  type LinkQuality,
} from './protocol'
import { Listing, type Told } from './listing'
import { loadKept } from './loadKept'
import type { Destination, Following } from './pieces'
import { remembered } from './storage'

const FIRST_WAIT_MS = 300
const LONGEST_WAIT_MS = 10_000
/** How much of a wait is left to chance, so that many tabs do not all return in the same instant. */
const SPREAD = 0.3
/** Only a connection that stayed this long counts as the server being back. */
const STEADY_MS = 5000
/** The waits between tries while a call is on. */
const CALL_WAITS_MS = [1000, 2000, 4000, 8000, 15_000]
/** Under which the tab keeps the project the person chose. */
const PROJECT_KEY = 'project'
/** Delays kept to tell how the way is now. */
const DELAYS = 10
/** Kept once this browser was in, to tell an expired session from a first visit. */
const ENTERED_KEY = 'entered'
/** The close code of a session that was ended. */
const ENDED = 1008

/** The commands that say something of the person. */
type Saying = Extract<Command, { type: 'create' | 'send' | 'steer' | 'stopAndSend' }>
const saying = (command: Command): command is Saying =>
  command.type === 'create' || command.type === 'send' || command.type === 'steer' || command.type === 'stopAndSend'

type Waiting = {
  frame: Command & { request: number }
  /** When it was written, to tell how long the answer takes. Absent when it waited for a connection. */
  sent?: number
  /** Only for questions. */
  asker?: { resolve: (value: unknown) => void; reject: (reason: Error) => void }
}

const REFUSED_WITH: Partial<Record<number, Reason>> = { 401: 'noSession', 404: 'missing', 409: 'full', 413: 'tooBig', 507: 'noSpace' }
export const refusalOf = (status: number): Reason => REFUSED_WITH[status] ?? 'server'

/** What goes in one request of a big file. One no larger goes whole. */
export const PIECE = 8 * 1024 * 1024
/** Where the files still on their way in pieces are kept, to go on after the page is loaded again. */
export const KEPT = 'sending'
/** Where what was said while files were on the way is kept, with the files that go whole. */
export const WAITING = 'waiting'
/** What the browser makes pictures of before it goes. */
const VIDEO = /\.(mp4|mov|webm)$/i
const HEIC = /\.hei[cf]$/i
/** Loaded only for a big file. */
const pieces = () => import('./pieces')

export const liveAddress = (page: { protocol: string; host: string }): string =>
  `${page.protocol === 'https:' ? 'wss' : 'ws'}://${page.host}/live`

/** The server, through one WebSocket that is opened again whenever it falls. */
export class LiveServer implements Connection {
  #address: string
  #emit: (event: ServerEvent) => void = () => {}
  #socket: WebSocket | undefined
  /** Conversations on this tab, each with the last event seen, which is where the next connection goes on. */
  #shown = new Map<string, number | undefined>()
  /** Commands without a reply yet, in the order they were given. */
  #waiting = new Map<number, Waiting>()
  #requests = 0
  #listing = new Listing()
  #uploads = 0
  /** How to give up each file going in pieces. */
  #stopping = new Map<number, AbortController>()
  /** What one file may weigh, as the server said. Until it does, what every server lets in. */
  #largest = LARGEST_FILE
  /** Conversations with files on the way, and what waits so that the agents find them there. */
  #held = new Map<string, { files: number; commands: Order[]; whole: Map<File, number> }>()
  /** What a page left waiting is taken up once, when it is known who is here. */
  #restored = false
  #run: string | undefined
  /** With the voice on, an attached sound is written down as it is kept. */
  #hearsAttached = false
  /** Said on each connection, and part of every workspace of it. */
  #me: Me | undefined
  /** The conversation on screen while the tab is visible, said again on every new connection. */
  #watched: string | undefined
  /** How this browser looks, said again on every new connection. */
  #look: Look | undefined
  /** The project this tab shows, asked for again on every new connection. */
  #projectId = remembered.read(PROJECT_KEY)
  #failures = 0
  #welcomedAt: number | undefined
  #retry: ReturnType<typeof setTimeout> | undefined
  #call: CallListener | undefined
  #quality: LinkQuality = { delays: [], drops: [] }

  constructor(address: string) {
    this.#address = address
  }

  start(onEvent: (event: ServerEvent) => void): void {
    this.#emit = onEvent
    window.addEventListener('online', this.#retryNow)
    document.addEventListener('visibilitychange', () => {
      if (document.visibilityState === 'visible') this.#retryNow()
    })
    this.#connect()
    // What was on its way when the page was left goes on.
    void this.#resume()
  }

  async #resume(): Promise<void> {
    if (!('caches' in window) || !(await caches.has(KEPT))) return
    const { keptSendings } = await pieces()
    for (const { id, file, to } of await keptSendings()) void this.#sendPieces(to, file, id)
  }

  settled(): boolean {
    return this.#waiting.size === 0 && this.#held.size === 0 && this.#stopping.size === 0
  }

  open(conversationId: string): void {
    this.#command({ type: 'open', conversationId })
  }

  ask<Q extends Question>(question: Q): Promise<ReplyTo<Q['type']>> {
    return new Promise((resolve, reject) => {
      this.#command(question, { resolve: resolve as (value: unknown) => void, reject })
    })
  }

  create(conversationId: string, agentIds: string[], message: Message, files: File[] = [], folderId?: string, keepsNothing?: boolean): void {
    this.#shown.set(conversationId, undefined)
    this.attach(conversationId, files)
    this.#command({ type: 'create', conversationId, agentIds, message: written(message), folderId, keepsNothing })
  }

  async keepFile(file: File, following?: Following): Promise<Item> {
    if (file.size > this.#largest) throw new Refusal('tooBig')
    if (file.size > PIECE) return (await pieces()).sendInPieces(file, { name: file.name }, following ?? { signal: new AbortController().signal })
    return this.#posted(`/documents?${new URLSearchParams({ name: file.name })}`, file)
  }

  keepSkillFile(file: File): Promise<SkillFile> {
    return this.#posted(`/skill-files?${new URLSearchParams({ name: file.name })}`, file)
  }

  async attachToMail(draft: string, file: File): Promise<MailDraft> {
    if (file.size > this.#largest) throw new Refusal('tooBig')
    return this.#posted(`/mail-files?${new URLSearchParams({ draft, name: file.name })}`, file)
  }

  /** Says again what a page that was left had waiting, after the files it waited for. */
  async #restore(): Promise<void> {
    if (!('caches' in window) || !(await caches.has(WAITING))) return
    const { keptWaiting } = await pieces()
    for (const { conversationId, by, commands, files } of await keptWaiting()) {
      // Another person who entered on this browser says nothing of who was here.
      if (by !== this.#me?.id) continue
      const release = this.#hold(conversationId)
      for (const command of commands) {
        if (command.type === 'create') this.#shown.set(conversationId, undefined)
        this.#command(command)
      }
      this.attach(conversationId, files)
      release()
    }
  }

  /** Writes down what a conversation waits with as it is now, or forgets it once nothing waits. */
  #keep(conversationId: string): void {
    if (!('caches' in window)) return
    void pieces().then(({ keepWaiting }) => {
      const held = this.#held.get(conversationId)
      keepWaiting(conversationId, held && { by: this.#me?.id, commands: held.commands, files: [...held.whole.keys()] })
    })
  }

  cancelUpload(id: number): void {
    this.#stopping.get(id)?.abort()
  }

  /** `row` is the line of a sending that stopped, which the new try takes. */
  async #sendPieces(to: Destination, file: Blob, begun?: string, row?: number): Promise<void> {
    const { conversation } = to
    // What is said meanwhile waits for the file.
    const release = conversation === undefined ? undefined : this.#hold(conversation)
    const { sendInPieces, keepSending, forgetSending, giveUp } = await pieces()
    const upload: Upload = { id: row ?? ++this.#uploads, name: to.name, bytes: file.size, sent: 0, stoppable: true }
    const tell = (change: Partial<Upload>) => conversation && this.#emit({ type: 'upload', conversationId: conversation, upload: { ...upload, ...change } })
    const stop = new AbortController()
    this.#stopping.set(upload.id, stop)
    let id = begun
    tell({})
    try {
      await sendInPieces(file, to, {
        id,
        signal: stop.signal,
        begun: (made) => {
          id = made
          void keepSending({ id: made, file, to })
        },
        progress: (sent) => tell({ sent }),
      })
      tell({ done: true })
    } catch (error) {
      if (!stop.signal.aborted) {
        const refusal = error instanceof Refusal ? error.reason : 'server'
        // What the server no longer has is sent from the start; anything else goes on from where it stopped.
        const kept = refusal === 'missing' ? undefined : id
        const again = () => {
          if (kept) void keepSending({ id: kept, file, to })
          void this.#sendPieces(to, file, kept, upload.id)
        }
        tell({ refusal, ...(refusal !== 'tooBig' && { again }) })
      } else {
        tell({ done: true })
        if (id) void giveUp(id)
      }
    } finally {
      if (id) void forgetSending(id)
      this.#stopping.delete(upload.id)
      release?.()
    }
  }

  attach(conversationId: string, files: File[]): void {
    for (const file of files) this.#upload(conversationId, file)
  }

  removeAttachment(conversationId: string, id: string): void {
    this.#command({ type: 'removeAttachment', conversationId, id })
  }

  async notePiece(id: string, number: number, sound: Blob): Promise<number> {
    return (await fetch(`/noting/${id}/${number}`, { method: 'POST', body: await light(sound) })).status
  }

  async keepPhoto(photo: Blob, color: string): Promise<void> {
    const response = await fetch(`/background?${new URLSearchParams({ color })}`, { method: 'POST', body: photo })
    if (!response.ok) throw new Refusal(refusalOf(response.status), 'not kept')
  }

  faceAddress(person: string, taken: number): string {
    return `/faces/${person}?taken=${taken}`
  }

  groupPhotoAddress(conversationId: string, taken: number): string {
    return `/faces/group/${conversationId}?taken=${taken}`
  }

  photoAddress(taken: number): string {
    return `/background?taken=${taken}`
  }

  async hear(recording: File, keep?: Keep): Promise<string> {
    const release = keep && this.#hold(keep.conversationId)
    try {
      return (await this.#posted<{ text: string }>(hearAddress(recording.name, keep), await lightened(recording))).text
    } finally {
      release?.()
    }
  }

  /** What is made of a file sent whole, answered at once. */
  async #posted<T>(address: string, file: File): Promise<T> {
    const response = await fetch(address, { method: 'POST', body: file })
    if (!response.ok) throw new Refusal(refusalOf(response.status), 'not kept')
    return (await response.json()) as T
  }

  async sound(of: Sound, signal: AbortSignal): Promise<ReadableStream<Uint8Array>> {
    const address = 'attachmentId' in of ? `/files/${of.attachmentId}` : `/speak/${'voice' in of ? `voice/${of.voice}` : 'fileId' in of ? `file/${of.fileId}` : of.messageId}?language=${of.language}`
    const piece = 'piece' in of && of.piece ? `&piece=${encodeURIComponent(of.piece)}` : ''
    const response = await fetch(address + piece, { signal })
    if (!response.ok || !response.body) throw new Refusal('server', 'no sound')
    return response.body
  }

  wholeFile(conversationId: string, path: string): Promise<DiffLine[]> {
    return this.ask({ type: 'wholeFile', conversationId, path })
  }

  /** Only worth something now: it is not kept for when the connection comes back. */
  typing(conversationId: string, text: string): void {
    this.#write({ type: 'typing', conversationId, text, request: ++this.#requests })
  }

  watching(conversationId?: string, here?: boolean): void {
    this.#watched = conversationId
    this.#writeWatched(here)
  }

  #writeWatched(here?: boolean): void {
    this.#write({ type: 'watching', conversationId: this.#watched, here, request: ++this.#requests })
  }

  device(look: Look): void {
    this.#look = look
    this.#writeLook()
  }

  #writeLook(): void {
    if (this.#look) this.#write({ type: 'setDevice', look: this.#look, request: ++this.#requests })
  }

  send(conversationId: string, message: Message): void {
    this.#command({ type: 'send', conversationId, message: written(message) })
  }

  steer(conversationId: string, message: Message, agentId: string): void {
    this.#command({ type: 'steer', conversationId, agentId, message: written(message) })
  }

  stopAndSend(conversationId: string, message: Message, agentId: string): void {
    this.#command({ type: 'stopAndSend', conversationId, agentId, message: written(message) })
  }

  react(conversationId: string, messageId: string, sign?: Sign, say?: NewMessage): void {
    this.#command({ type: 'react', conversationId, messageId, sign, say })
  }

  reassign(conversationId: string, messageId: string, agentId: string): void {
    this.#command({ type: 'reassign', conversationId, messageId, agentId })
  }

  stop(conversationId: string, agentId: string): void {
    this.#command({ type: 'stop', conversationId, agentId })
  }

  resume(conversationId: string, agentId: string): void {
    this.#command({ type: 'resume', conversationId, agentId })
  }

  waitReset(conversationId: string, agentId: string): void {
    this.#command({ type: 'waitReset', conversationId, agentId })
  }

  rename(conversationId: string, title: string): void {
    this.#command({ type: 'renameConversation', conversationId, title })
  }

  remove(conversationId: string): void {
    this.#command({ type: 'removeConversation', conversationId })
  }

  browser(conversationId: string, events: BrowserEvents, open: OpenBrowser): BrowserLine {
    return open(this.#address, conversationId, events)
  }

  async terminal(id: string, events: TerminalEvents): Promise<TerminalLine> {
    // Comes with the screen of the terminal, not with the first one.
    const { connectTerminal } = await import('./terminalLine')
    return connectTerminal(this.#address, id, events, (question) => this.ask(question))
  }

  linkQuality(): LinkQuality {
    return this.#quality
  }

  onCall(listener?: CallListener): void {
    this.#call = listener
  }

  callSound(samples: ArrayBuffer): void {
    this.#bytes(MICROPHONE_FRAME, new Uint8Array(samples))
  }

  callPicture(jpeg: Uint8Array): void {
    this.#bytes(PICTURE_FRAME, jpeg)
  }

  #bytes(kind: number, rest: Uint8Array): void {
    if (this.#socket?.readyState !== WebSocket.OPEN) return
    const frame = new Uint8Array(rest.byteLength + 1)
    frame[0] = kind
    frame.set(rest, 1)
    this.#socket.send(frame)
  }

  reconnect(): void {
    this.#failures = 0
    clearTimeout(this.#retry)
    this.#connect()
  }

  #connect = (): void => {
    this.#retry = undefined
    const socket = new WebSocket(this.#address)
    this.#socket = socket
    socket.binaryType = 'arraybuffer'
    socket.onopen = () => {
      this.#write({ type: 'start', run: this.#run, projectId: this.#projectId, zone: Intl.DateTimeFormat().resolvedOptions().timeZone, contract: CONTRACT, least: LEAST_CONTRACT, open: [...this.#shown].map(([id, seq]) => ({ id, seq })), parts: true })
      this.#listing.again()
      this.#writeLook()
      if (this.#watched !== undefined) this.#writeWatched()
      for (const waiting of this.#waiting.values()) {
        waiting.sent = undefined
        this.#write(waiting.frame)
      }
    }
    socket.onmessage = ({ data }: MessageEvent<string | ArrayBuffer>) => {
      if (typeof data === 'string') this.#receive(JSON.parse(data) as ServerFrame)
      else if (new Uint8Array(data, 0, 1)[0] === SPEECH_FRAME) this.#call?.sound(data.slice(1))
    }
    socket.onclose = ({ code }) => void this.#fell(code)
  }

  /** A browser is not told why a connection was refused, so the server is asked whether it may come in at all. */
  async #fell(code: number): Promise<void> {
    const welcomed = this.#welcomedAt !== undefined
    // A tab out of sight is put to sleep by the browser, which says nothing of the way.
    if (welcomed && code !== ENDED && document.visibilityState === 'visible') this.#quality.drops.push(Date.now())
    // A server that cannot be reached says nothing about the door, and the connection is tried again.
    const at = !welcomed || code === ENDED ? await stand() : undefined
    if (typeof at === 'object') {
      this.#welcomedAt = undefined
      this.#emit({ type: 'link', link: { state: 'signedOut', expired: remembered.read(ENTERED_KEY) !== undefined, ...at } })
    } else this.#reconnectLater()
  }

  #reconnectLater(): void {
    if (this.#welcomedAt !== undefined && Date.now() - this.#welcomedAt >= STEADY_MS) this.#failures = 0
    this.#welcomedAt = undefined
    const usual = Math.min(LONGEST_WAIT_MS, FIRST_WAIT_MS * 2 ** this.#failures) * (1 - SPREAD * Math.random())
    const wait = this.#call ? CALL_WAITS_MS[Math.min(this.#failures, CALL_WAITS_MS.length - 1)]! : usual
    this.#failures++
    this.#retry = setTimeout(this.#connect, wait)
    this.#emit({ type: 'link', link: { state: 'offline', retryAt: Date.now() + wait } })
  }

  /** The browser found the network again, or the person is back: no reason to keep waiting. */
  #retryNow = (): void => {
    if (this.#retry === undefined) return
    clearTimeout(this.#retry)
    this.#connect()
  }

  /** The bytes are the one thing that does not go through the socket. */
  #upload(conversationId: string, file: File): void {
    if (this.#hearsAttached && file.type.startsWith('audio/')) return void this.#uploadHeard(conversationId, file)
    this.#asItIs(conversationId, file)
    if (VIDEO.test(file.name) || HEIC.test(file.name)) void this.#uploadPictured(conversationId, file)
  }

  /** `of` is what the person attached, which `file` may have been made from. */
  #asItIs(conversationId: string, file: File, of = file): void {
    this.#post(conversationId, file, `/files?${new URLSearchParams({ conversation: conversationId, name: file.name })}`, of)
  }

  /** After a photo or a video, the pictures of it that a bot can see, and what is heard in it. */
  async #uploadPictured(conversationId: string, file: File): Promise<void> {
    const video = VIDEO.test(file.name)
    const release = this.#hold(conversationId, file)
    try {
      const { picturesOf } = await import('./media')
      const pictures = await picturesOf(file, video)
      for (const picture of pictures ?? []) this.#asItIs(conversationId, picture, file)
      let unread = pictures === undefined
      if (video && this.#hearsAttached) {
        const { wavPieces, PIECE_SECONDS } = await import('../voice/sound')
        const sounds = await wavPieces(file, file.name.replace(VIDEO, '')).catch(() => undefined)
        for (const [at, sound] of (sounds ?? []).entries()) {
          this.#post(conversationId, await lightened(sound), hearAddress(sound.name, { conversationId, from: at * PIECE_SECONDS }), file)
        }
        unread ||= sounds === undefined
      }
      if (unread) {
        const upload: Upload = { id: ++this.#uploads, name: file.name, bytes: file.size, sent: 0, refusal: 'unread' }
        this.#emit({ type: 'upload', conversationId, upload })
      }
    } finally {
      release()
    }
  }

  /** As the recordings of the screen go, so that what was said is written down beside it. */
  async #uploadHeard(conversationId: string, file: File): Promise<void> {
    const release = this.#hold(conversationId, file)
    try {
      const { wavPieces } = await import('../voice/sound')
      for (const piece of await wavPieces(file, file.name.replace(/\.[^.]*$/, ''))) {
        this.#post(conversationId, await lightened(piece), hearAddress(piece.name, { conversationId }), file)
      }
    } catch {
      // A sound this browser cannot read goes as any other file.
      this.#asItIs(conversationId, file)
    } finally {
      release()
    }
  }

  /**
   * Keeps messages of the conversation waiting until what is given back is called. `of` is a file
   * that goes whole, to be sent again if the page is left; one in pieces goes on by itself.
   */
  #hold(conversationId: string, of?: File): () => void {
    const held = this.#held.get(conversationId) ?? { files: 0, commands: [], whole: new Map<File, number>() }
    this.#held.set(conversationId, held)
    held.files++
    const whole = of && of.size <= PIECE ? of : undefined
    if (whole) held.whole.set(whole, (held.whole.get(whole) ?? 0) + 1)
    return () => {
      if (whole) {
        const left = held.whole.get(whole)! - 1
        if (left > 0) held.whole.set(whole, left)
        else held.whole.delete(whole)
      }
      const done = --held.files === 0
      if (done) this.#held.delete(conversationId)
      if (held.commands.length > 0) this.#keep(conversationId)
      if (done) for (const command of held.commands) this.#command(command)
    }
  }

  #post(conversationId: string, file: File, address: string, of: File, row?: number): void {
    if (file.size <= this.#largest && file.size > PIECE) return void this.#sendPieces({ name: file.name, conversation: conversationId }, file)
    const upload: Upload = { id: row ?? ++this.#uploads, name: file.name, bytes: file.size, sent: 0 }
    const tell = (change: Partial<Upload>) => this.#emit({ type: 'upload', conversationId, upload: { ...upload, ...change } })
    if (file.size > this.#largest) return tell({ refusal: 'tooBig' })
    tell({})
    const release = this.#hold(conversationId, of)

    const request = new XMLHttpRequest()
    request.open('POST', address)
    request.upload.onprogress = ({ loaded }) => tell({ sent: loaded })
    // Comes however it ends.
    request.onloadend = () => {
      if (request.status === 201 || request.status === 200) tell({ sent: file.size, done: true })
      else {
        const refusal = refusalOf(request.status)
        const again = () => this.#post(conversationId, file, address, of, upload.id)
        // No status at all is a connection that fell.
        tell({ refusal, ...(request.status === 0 && { dropped: true }), ...(refusal !== 'tooBig' && { again }) })
      }
      release()
    }
    request.send(file)
  }

  #command(command: Command, asker?: Waiting['asker']): void {
    if (saying(command)) {
      const held = this.#held.get(command.conversationId)
      if (held) {
        held.commands.push(command)
        this.#keep(command.conversationId)
        return
      }
    }
    const frame = { ...command, request: ++this.#requests }
    const sent = this.#socket?.readyState === WebSocket.OPEN ? performance.now() : undefined
    this.#waiting.set(frame.request, { frame, asker, sent })
    this.#write(frame)
  }

  /** While there is no connection nothing is lost: commands stay in `#waiting` until the next one. */
  #write(frame: TabFrame): void {
    if (this.#socket?.readyState === WebSocket.OPEN) this.#socket.send(JSON.stringify(frame))
  }

  #receive(frame: ServerFrame): void {
    if (frame.type === 'welcome') {
      // Another run of the server counts from the start again.
      if (frame.run !== this.#run) for (const id of this.#shown.keys()) this.#shown.set(id, undefined)
      this.#run = frame.run
      this.#me = frame.me
      this.#welcomedAt = Date.now()
      remembered.write(ENTERED_KEY, 'yes')
      const renew = (frame.version !== undefined && frame.version !== __VERSION__) || (frame.contract ?? 1) < LEAST_CONTRACT
      this.#emit({ type: 'link', link: { state: 'online', ...(renew && { renew: frame.version ?? '' }) } })
    } else if (frame.type === 'reply') {
      this.#settle(frame)
    } else if (frame.type === 'call') {
      this.#call?.news(frame)
    } else if (frame.type === 'listed') {
      const told = this.#listing.listed(frame.conversations, frame.rest)
      if (told) this.#show(told)
    } else if (frame.type !== 'alarm') {
      // The alarms are asked of the app of a phone alone, and no page is one.
      if (frame.type === 'conversation') this.#shown.set(frame.conversation.id, frame.seq)
      else if (frame.type === 'workspace') {
        this.#projectId = frame.workspace.project?.id
        this.#hearsAttached = frame.workspace.voice === 'on'
        this.#largest = frame.workspace.largestFile ?? LARGEST_FILE
        if (!this.#restored) {
          this.#restored = true
          void this.#restore()
        }
        this.#show(this.#listing.workspace(frame.workspace))
        return
      }
      else if (frame.type === 'removed') this.#shown.delete(frame.conversationId)
      // What this page does not know of is of no conversation it shows.
      else if ('conversationId' in frame && 'seq' in frame) this.#shown.set(frame.conversationId, frame.seq)
      this.#emit(frame)
    }
  }

  #show({ workspace, ask }: Told): void {
    this.#emit({ type: 'workspace', workspace: this.#me ? { ...workspace, me: this.#me } : workspace })
    if (ask) this.#write({ type: 'listMore', request: ++this.#requests })
  }

  #settle(reply: Extract<ServerFrame, { type: 'reply' }>): void {
    const waiting = this.#waiting.get(reply.request)
    if (!waiting) return
    this.#waiting.delete(reply.request)
    const { frame, asker, sent } = waiting
    if (sent !== undefined) this.#quality.delays = [...this.#quality.delays.slice(1 - DELAYS), performance.now() - sent]
    const { error, reason = 'server', code } = reply
    if (error !== undefined) console.warn(`the server refused to ${frame.type}: ${error}`)

    if (!asker) {
      if (error !== undefined) this.#takeBack(frame as Order, reason)
      else if (saying(frame)) void loadKept().then((kept) => kept.forgetSent(frame.message.id))
      return
    }
    if (error !== undefined) return asker.reject(new Refusal(reason, error, code))
    // Only a choice is remembered between visits, not whatever each tab happens to show.
    if (frame.type === 'project') remembered.write(PROJECT_KEY, frame.projectId)
    const { type: _, request, ...answer } = reply
    const [value] = Object.values(answer)
    if (value !== undefined) return asker.resolve(value)
    // Done, unless the question was one of those that wait for something.
    const done = () => asker.resolve(undefined)
    void import('./answers').then(({ ANSWERED_IN }) => {
      const field = (ANSWERED_IN as Partial<Record<Command['type'], string>>)[frame.type]
      if (field) asker.reject(new Refusal('server', `the reply came without ${field}`))
      else done()
    }, done)
  }

  /** The screen already showed what was asked for, so the server is asked how things really are. */
  #takeBack(order: Order, reason: Reason): void {
    const { type, conversationId } = order
    if (type === 'create') this.#shown.delete(conversationId)
    // Asking again for what could not be opened would go on forever.
    else if (type !== 'open') this.open(conversationId)
    if (saying(order)) {
      this.#emit({ type: 'refused', command: order.type, conversationId, message: order.message, reason })
    }
  }
}

/** What of a message of the person goes to the server. */
const written = ({ id, text, quotes, uses }: Message): NewMessage => ({ id, text, ...(quotes?.length && { quotes }), ...(uses?.length && { uses }) })

/** Loaded with the first recording: nothing of it is in the first screen. */
const light = async (sound: Blob) => (await import('../voice/light')).light(sound)

/** The same, for a file that keeps its name: the server tells what it is by what is in it. */
const lightened = async (file: File) => {
  const sound = await light(file)
  return sound === file ? file : new File([sound], file.name, { type: sound.type })
}

const hearAddress = (name: string, keep?: Keep): string =>
  `/hear?${new URLSearchParams({
    name,
    ...(keep && { conversation: keep.conversationId }),
    ...(keep?.messageId && { message: keep.messageId }),
    ...(keep?.from !== undefined && { from: String(keep.from) }),
  })}`

/** Whether this browser may come in, and when not how its door stands. Nothing when the server cannot be reached. */
export async function stand(): Promise<'in' | { door?: Door; waiting?: true } | undefined> {
  let reply: Response
  try {
    reply = await fetch('/session')
  } catch {
    return undefined
  }
  if (reply.status === 202) return { waiting: true }
  if (reply.status !== 401) return reply.status === 204 ? 'in' : undefined
  try {
    return { door: (await reply.json()) as Door }
  } catch {
    // A door that refuses without a word.
    return {}
  }
}
