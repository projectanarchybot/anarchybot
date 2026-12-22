import type { Command, Connection, Message, Older, ServerEvent, ServerFrame, TabFrame } from './protocol'

const FIRST_WAIT_MS = 300
const LONGEST_WAIT_MS = 10_000
/** How much of a wait is left to chance, so that many tabs do not all return in the same instant. */
const SPREAD = 0.3
/** Only a connection that stayed this long counts as the server being back. */
const STEADY_MS = 5000

type Waiting = {
  frame: Command & { request: number }
  older?: { resolve: (older: Older) => void; reject: (reason: Error) => void }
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
  #run: string | undefined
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

  older(conversationId: string, before: string): Promise<Older> {
    return new Promise((resolve, reject) => this.#command({ type: 'older', conversationId, before }, { resolve, reject }))
  }

  create(conversationId: string, agentIds: string[], { id, text }: Message): void {
    this.#shown.set(conversationId, undefined)
    this.#command({ type: 'create', conversationId, agentIds, message: { id, text } })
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
      this.#write({ type: 'start', run: this.#run, open: [...this.#shown].map(([id, seq]) => ({ id, seq })) })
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

  #command(command: Command, older?: Waiting['older']): void {
    const frame = { ...command, request: ++this.#requests }
    this.#waiting.set(frame.request, { frame, older })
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
      else if (frame.type !== 'workspace') this.#shown.set(frame.conversationId, frame.seq)
      this.#emit(frame)
    }
  }

  #settle({ request, error, older }: Extract<ServerFrame, { type: 'reply' }>): void {
    const waiting = this.#waiting.get(request)
    if (!waiting) return
    this.#waiting.delete(request)
    if (error !== undefined) console.warn(`the server refused to ${waiting.frame.type}: ${error}`)

    if (waiting.older) {
      if (older) waiting.older.resolve(older)
      else waiting.older.reject(new Error(error ?? 'the reply came without the older messages'))
    } else if (error !== undefined) {
      this.#takeBack(waiting.frame)
    }
  }

  /** The screen already showed what was asked for, so the server is asked how things really are. */
  #takeBack({ type, conversationId }: Command): void {
    if (type === 'create') this.#shown.delete(conversationId)
    // Asking again for what could not be opened would go on forever.
    else if (type !== 'open') this.open(conversationId)
  }
}
