import {
  ANSWERED_IN,
  type Command,
  type Connection,
  type DiffLine,
  LARGEST_FILE,
  type Message,
  type Order,
  type Question,
  type ReplyTo,
  type ServerEvent,
  type ServerFrame,
  type TabFrame,
  type Upload,
  type UploadRefusal,
} from './protocol'

const FIRST_WAIT_MS = 300
const LONGEST_WAIT_MS = 10_000
/** How much of a wait is left to chance, so that many tabs do not all return in the same instant. */
const SPREAD = 0.3
/** Only a connection that stayed this long counts as the server being back. */
const STEADY_MS = 5000
/** Under which the tab keeps the project the person chose. */
const PROJECT_KEY = 'project'

type Waiting = {
  frame: Command & { request: number }
  /** Only for questions. */
  asker?: { resolve: (value: unknown) => void; reject: (reason: Error) => void }
}

const REFUSED_WITH: Partial<Record<number, UploadRefusal>> = {
  401: 'noSession',
  409: 'full',
  413: 'tooBig',
  507: 'noSpace',
}

/** A browser that keeps nothing still shows the page: it only forgets the choice. */
const remembered = {
  read(): string | undefined {
    try {
      return globalThis.localStorage?.getItem(PROJECT_KEY) ?? undefined
    } catch {
      return undefined
    }
  },
  write(projectId: string): void {
    try {
      globalThis.localStorage?.setItem(PROJECT_KEY, projectId)
    } catch {
      // Full or forbidden: the choice then lasts while the tab does.
    }
  },
}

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
  #uploads = 0
  /** Conversations with files on the way, and what waits so that the agents find them there. */
  #held = new Map<string, { files: number; commands: Order[] }>()
  #run: string | undefined
  /** The project this tab shows, asked for again on every new connection. */
  #projectId = remembered.read()
  #failures = 0
  #welcomedAt: number | undefined
  #retry: ReturnType<typeof setTimeout> | undefined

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
  }

  open(conversationId: string): void {
    this.#command({ type: 'open', conversationId })
  }

  ask<Q extends Question>(question: Q): Promise<ReplyTo<Q['type']>> {
    return new Promise((resolve, reject) => {
      this.#command(question, { resolve: resolve as (value: unknown) => void, reject })
    })
  }

  create(conversationId: string, agentIds: string[], { id, text }: Message, files: File[] = []): void {
    this.#shown.set(conversationId, undefined)
    this.attach(conversationId, files)
    this.#command({ type: 'create', conversationId, agentIds, message: { id, text } })
  }

  attach(conversationId: string, files: File[]): void {
    for (const file of files) this.#upload(conversationId, file)
  }

  removeAttachment(conversationId: string, id: string): void {
    this.#command({ type: 'removeAttachment', conversationId, id })
  }

  wholeFile(conversationId: string, path: string): Promise<DiffLine[]> {
    return this.ask({ type: 'wholeFile', conversationId, path })
  }

  send(conversationId: string, { id, text }: Message): void {
    this.#command({ type: 'send', conversationId, message: { id, text } })
  }

  stop(conversationId: string, agentId: string): void {
    this.#command({ type: 'stop', conversationId, agentId })
  }

  resume(conversationId: string, agentId: string): void {
    this.#command({ type: 'resume', conversationId, agentId })
  }

  #connect = (): void => {
    this.#retry = undefined
    const socket = new WebSocket(this.#address)
    this.#socket = socket
    socket.onopen = () => {
      this.#write({ type: 'start', run: this.#run, projectId: this.#projectId, open: [...this.#shown].map(([id, seq]) => ({ id, seq })) })
      for (const { frame } of this.#waiting.values()) this.#write(frame)
    }
    socket.onmessage = ({ data }) => this.#receive(JSON.parse(data as string) as ServerFrame)
    socket.onclose = () => this.#reconnectLater()
  }

  #reconnectLater(): void {
    if (this.#welcomedAt !== undefined && Date.now() - this.#welcomedAt >= STEADY_MS) this.#failures = 0
    this.#welcomedAt = undefined
    const wait = Math.min(LONGEST_WAIT_MS, FIRST_WAIT_MS * 2 ** this.#failures) * (1 - SPREAD * Math.random())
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
    const upload: Upload = { id: ++this.#uploads, name: file.name, bytes: file.size, sent: 0 }
    const tell = (change: Partial<Upload>) => this.#emit({ type: 'upload', conversationId, upload: { ...upload, ...change } })
    if (file.size > LARGEST_FILE) return tell({ refusal: 'tooBig' })
    tell({})
    const held = this.#held.get(conversationId) ?? { files: 0, commands: [] }
    this.#held.set(conversationId, held)
    held.files++

    const request = new XMLHttpRequest()
    request.open('POST', `/files?${new URLSearchParams({ conversation: conversationId, name: file.name })}`)
    request.upload.onprogress = ({ loaded }) => tell({ sent: loaded })
    // Comes however it ends.
    request.onloadend = () => {
      if (request.status === 201) tell({ sent: file.size, done: true })
      else tell({ refusal: REFUSED_WITH[request.status] ?? 'failed' })
      if (--held.files > 0) return
      this.#held.delete(conversationId)
      for (const command of held.commands) this.#command(command)
    }
    request.send(file)
  }

  #command(command: Command, asker?: Waiting['asker']): void {
    if (command.type === 'create' || command.type === 'send') {
      const held = this.#held.get(command.conversationId)
      if (held) {
        held.commands.push(command)
        return
      }
    }
    const frame = { ...command, request: ++this.#requests }
    this.#waiting.set(frame.request, { frame, asker })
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
      this.#welcomedAt = Date.now()
      this.#emit({ type: 'link', link: { state: 'online' } })
    } else if (frame.type === 'reply') {
      this.#settle(frame)
    } else {
      if (frame.type === 'conversation') this.#shown.set(frame.conversation.id, frame.seq)
      else if (frame.type === 'workspace') this.#projectId = frame.workspace.project?.id
      else this.#shown.set(frame.conversationId, frame.seq)
      this.#emit(frame)
    }
  }

  #settle(reply: Extract<ServerFrame, { type: 'reply' }>): void {
    const waiting = this.#waiting.get(reply.request)
    if (!waiting) return
    this.#waiting.delete(reply.request)
    const { frame, asker } = waiting
    const { error } = reply
    if (error !== undefined) console.warn(`the server refused to ${frame.type}: ${error}`)

    if (!asker) {
      if (error !== undefined) this.#takeBack(frame as Order)
      return
    }
    const field = (ANSWERED_IN as Partial<Record<Command['type'], keyof typeof reply>>)[frame.type]
    const value = field && reply[field]
    if (error !== undefined) asker.reject(new Error(error))
    else if (field && value === undefined) asker.reject(new Error(`the reply came without ${field}`))
    else {
      // Only a choice is remembered between visits, not whatever each tab happens to show.
      if (frame.type === 'project') remembered.write(frame.projectId)
      asker.resolve(value)
    }
  }

  /** The screen already showed what was asked for, so the server is asked how things really are. */
  #takeBack({ type, conversationId }: Order): void {
    if (type === 'create') this.#shown.delete(conversationId)
    // Asking again for what could not be opened would go on forever.
    else if (type !== 'open') this.open(conversationId)
  }
}
