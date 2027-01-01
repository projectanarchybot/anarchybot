import { expect, type Page, type WebSocketRoute } from '@playwright/test'
import { CONTRACT, LEAST_CONTRACT, type Activity, type ConversationEvent, type ServerFrame, type TabFrame, type Workspace } from '../src/lib/protocol'

export const workspace: Workspace = {
  project: { id: 'loja', name: 'loja', path: '~/loja' },
  projects: [{ id: 'loja', name: 'loja', path: '~/loja', conversations: 1 }],
  models: { claude: ['opus'], codex: ['gpt'] },
  agents: [
    { id: 'nina', name: 'Nina', role: 'Escreve', engine: 'claude', model: 'opus', shape: 'arch', color: 'orange' },
    { id: 'ivo', name: 'Ivo', role: 'Revisa', engine: 'codex', model: 'gpt', shape: 'leaf', color: 'green' },
    { id: 'tobias', name: 'Tobias', role: 'Integra', engine: 'codex', model: 'gpt', shape: 'clover', color: 'blue', removed: true },
  ],
  conversations: [{ id: 'c1', title: 'Carrinho vazio', agentIds: ['nina', 'tobias'], latest: 'Ontem' }],
  requests: [],
  live: [],
}

type Sent<T extends TabFrame['type']> = TabFrame & { type: T }
type Reply = Extract<ServerFrame, { type: 'reply' }>

/** Plays the server of the contract on the other side of the page's WebSocket. */
export class Server {
  #socket: WebSocketRoute | undefined
  #received: TabFrame[] = []
  #read = 0
  #seq = 0
  #answering?: (frame: TabFrame) => Partial<Reply>
  run = 'first'

  static async on(page: Page): Promise<Server> {
    const server = new Server()
    await page.routeWebSocket('/live', (socket) => {
      server.#socket = socket
      server.#answering = undefined
      socket.onMessage((data) => {
        const frame = JSON.parse(String(data)) as TabFrame
        server.#received.push(frame)
        if (server.#answering) server.#answer(frame)
      })
    })
    return server
  }

  get seq(): number {
    return this.#seq
  }

  /** The next frame of this kind the tab sends. */
  async next<T extends TabFrame['type']>(type: T): Promise<Sent<T>> {
    const find = () => this.#received.findIndex((frame, index) => index >= this.#read && frame.type === type)
    await expect.poll(find, { message: `waiting for ${type}` }).toBeGreaterThanOrEqual(0)
    const at = find()
    this.#read = at + 1
    return this.#received[at] as Sent<T>
  }

  send(frame: ServerFrame): void {
    this.#socket?.send(JSON.stringify(frame))
  }

  tell(event: ConversationEvent): void {
    this.send({ ...event, seq: ++this.#seq })
  }

  activities(...activities: Activity[]): void {
    this.tell({ type: 'activities', conversationId: 'c1', activities })
  }

  async welcome(shown: Workspace = workspace): Promise<Sent<'start'>> {
    const start = await this.next('start')
    this.send({ type: 'welcome', run: this.run })
    this.send({ type: 'workspace', workspace: shown })
    return start
  }

  /** Answers the next command of this kind, with what it asked for or why not. */
  async reply<T extends Exclude<TabFrame['type'], 'start'>>(type: T, answer: Partial<Reply> = {}): Promise<Sent<T>> {
    const frame = await this.next(type)
    this.send({ ...answer, type: 'reply', request: (frame as { request: number }).request })
    return frame
  }

  /** Answers, with nothing unless told otherwise, all that was asked and what still is on this connection, so that the tab waits for nothing. */
  answerAll(said: (frame: TabFrame) => Partial<Reply> = () => ({})): void {
    this.#answering = said
    for (const frame of this.#received) this.#answer(frame)
  }

  #answer(frame: TabFrame): void {
    if ('request' in frame) this.send({ ...this.#answering!(frame), type: 'reply', request: frame.request })
  }

  async drop(): Promise<void> {
    await this.#socket?.close()
  }
}

/** Opens the conversation of the cart, on a page already at it or at the list. */
export async function showCart(server: Server, page: Page, at = Date.now()): Promise<void> {
  await server.next('open')
  server.tell({
    type: 'conversation',
    conversation: {
      id: 'c1',
      title: 'Carrinho vazio',
      agentIds: ['nina', 'tobias'],
      messages: [{ id: 'old', agentId: 'tobias', at, text: 'Mensagem antiga.' }],
      hasOlder: false,
      activities: [],
    },
  })
  await expect(page.getByText('Mensagem antiga.')).toBeVisible()
}

export async function openConversation(page: Page): Promise<Server> {
  const server = await Server.on(page)
  await page.goto('/#/conversas')
  expect(await server.welcome()).toEqual({ type: 'start', zone: expect.any(String), contract: CONTRACT, least: LEAST_CONTRACT, open: [], parts: true })
  await showCart(server, page)
  return server
}
