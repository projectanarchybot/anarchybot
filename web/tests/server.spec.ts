import { expect, test, type Page, type WebSocketRoute } from '@playwright/test'
import type { Activity, ConversationEvent, FailureKind, ServerFrame, TabFrame, Workspace } from '../src/lib/protocol'

const workspace: Workspace = {
  project: { name: 'loja', path: '~/loja' },
  agents: [
    { id: 'nina', name: 'Nina', role: 'Escreve', engine: 'claude', shape: 'domes', color: 'orange' },
    { id: 'ivo', name: 'Ivo', role: 'Revisa', engine: 'codex', shape: 'leaf', color: 'green' },
    { id: 'tobias', name: 'Tobias', role: 'Integra', engine: 'codex', shape: 'pinwheel', color: 'blue', removed: true },
  ],
  conversations: [{ id: 'c1', title: 'Carrinho vazio', agentIds: ['nina', 'tobias'], latest: 'Ontem' }],
  live: [],
}

type Sent<T extends TabFrame['type']> = TabFrame & { type: T }

/** Plays the server of the contract on the other side of the page's WebSocket. */
class Server {
  #socket: WebSocketRoute | undefined
  #received: TabFrame[] = []
  #read = 0
  #seq = 0
  run = 'first'

  static async on(page: Page): Promise<Server> {
    const server = new Server()
    await page.routeWebSocket('/live', (socket) => {
      server.#socket = socket
      socket.onMessage((data) => server.#received.push(JSON.parse(String(data)) as TabFrame))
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

  async reply<T extends 'open' | 'send' | 'resume'>(type: T): Promise<Sent<T>> {
    const frame = await this.next(type)
    this.send({ type: 'reply', request: (frame as { request: number }).request })
    return frame
  }

  async drop(): Promise<void> {
    await this.#socket?.close()
  }
}

const composer = (page: Page) => page.getByRole('textbox', { name: 'Escreva para o time' })

async function openConversation(page: Page): Promise<Server> {
  const server = await Server.on(page)
  await page.goto('/')
  expect(await server.welcome()).toEqual({ type: 'start', open: [] })
  await server.next('open')
  server.tell({
    type: 'conversation',
    conversation: {
      id: 'c1',
      title: 'Carrinho vazio',
      agentIds: ['nina', 'tobias'],
      messages: [{ id: 'old', agentId: 'tobias', at: Date.now(), text: 'Mensagem antiga.' }],
      hasOlder: false,
      activities: [],
    },
  })
  await expect(page.getByText('Mensagem antiga.')).toBeVisible()
  await expect(page.getByRole('heading', { level: 2, name: 'Tobias' })).toBeVisible()
  return server
}

test('sends, receives a streamed answer and gets the rest after losing the connection', async ({ page }) => {
  const server = await openConversation(page)
  await composer(page).fill('Veja o carrinho')
  await composer(page).press('Enter')
  const { message } = await server.reply('send')
  expect(message.text).toBe('Veja o carrinho')

  server.tell({ type: 'message', conversationId: 'c1', message: { ...message, at: Date.now() } })
  server.tell({ type: 'message', conversationId: 'c1', message: { id: 'r1', agentId: 'nina', at: Date.now(), text: '', open: true } })
  server.activities({ agentId: 'nina', state: 'working', since: Date.now() })
  server.tell({ type: 'text', conversationId: 'c1', messageId: 'r1', text: 'Primeira parte, ' })
  await expect(page.getByText('Primeira parte,')).toBeVisible()
  await expect(page.getByText('Escrevendo')).toBeVisible()
  await expect(page.getByText('Veja o carrinho')).toHaveCount(1)

  const seen = server.seq
  await server.drop()
  await expect(page.getByText('Sem conexão com o servidor').last()).toBeVisible()
  const start = await server.welcome()
  expect(start).toEqual({ type: 'start', open: ['c1'], after: { run: 'first', seq: seen } })
  server.tell({ type: 'text', conversationId: 'c1', messageId: 'r1', text: 'segunda parte.' })
  server.tell({ type: 'closed', conversationId: 'c1', messageId: 'r1' })
  server.activities({ agentId: 'nina', state: 'done', tookMs: 2000 })
  await expect(page.getByText('Primeira parte, segunda parte.')).toBeVisible()
  await expect(page.getByText('Conectado de novo')).toBeVisible()
  await expect(page.locator('.caret')).toHaveCount(0)

  // A later list without the finished one leaves it on screen for its few seconds, then it goes.
  server.activities({ agentId: 'ivo', state: 'working', since: Date.now() })
  await expect(page.getByText('Ivo trabalhando')).toBeVisible()
  const done = page.getByText('Nina terminou', { exact: true })
  await expect(done.last()).toBeVisible()
  await expect(done).toHaveCount(0, { timeout: 6000 })
})

test('an answer that says nothing leaves no trace', async ({ page }) => {
  const server = await openConversation(page)
  const messages = page.locator('article')
  await expect(messages).toHaveCount(1)
  server.tell({ type: 'message', conversationId: 'c1', message: { id: 'empty', agentId: 'nina', at: Date.now(), text: '', open: true } })
  await expect(messages).toHaveCount(2)
  server.tell({ type: 'closed', conversationId: 'c1', messageId: 'empty' })
  await expect(messages).toHaveCount(1)
})

test('each kind of failure says what happened and what can be done', async ({ page }) => {
  const server = await openConversation(page)
  const failures: [FailureKind, string, string][] = [
    ['signedOut', 'O login do Claude venceu', 'Conectar'],
    ['quotaExceeded', 'O limite de uso acabou', 'Tentar de novo'],
    ['overloaded', 'O modelo está sobrecarregado', 'Tentar de novo'],
    ['contextFull', 'A conversa ficou grande demais', 'Tentar de novo'],
    ['serverStopped', 'O servidor parou no meio', 'Tentar de novo'],
    ['other', 'exit status 1', 'Tentar de novo'],
  ]
  for (const [kind, text, action] of failures) {
    server.activities({ agentId: 'nina', state: 'failed', kind, message: 'exit status 1' })
    await expect(page.getByText(text, { exact: true })).toBeVisible()
    await expect(page.getByRole('button', { name: action })).toBeVisible()
  }
  await page.getByRole('button', { name: 'Tentar de novo' }).click()
  expect(await server.reply('resume')).toMatchObject({ conversationId: 'c1', agentId: 'nina' })
})

test('a removed agent cannot be chosen nor called', async ({ page }) => {
  await openConversation(page)
  await composer(page).pressSequentially('@')
  await expect(page.getByRole('option')).toHaveText([/Nina/, /Ivo/])
  await page.getByRole('link', { name: 'Nova conversa' }).click()
  await expect(page.getByRole('checkbox')).toHaveCount(2)
  await expect(page.getByRole('checkbox', { checked: true })).toHaveCount(1)
})

test('a project with no agents and no conversations does not break the page', async ({ page }) => {
  const problems: string[] = []
  page.on('console', (one) => one.type() === 'error' && problems.push(one.text()))
  page.on('pageerror', (error) => problems.push(error.message))
  const server = await Server.on(page)
  await page.goto('/')
  await server.welcome({ ...workspace, agents: [], conversations: [] })
  await expect(page.getByRole('main')).toBeVisible()
  await page.getByRole('link', { name: 'Nova conversa' }).click()
  await page.getByRole('textbox', { name: 'Nova conversa' }).fill('@')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { level: 1, name: 'O que vamos fazer em loja?' })).toBeVisible()
  expect(problems).toEqual([])
})
