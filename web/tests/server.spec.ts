import { expect, test, type Page, type WebSocketRoute } from '@playwright/test'
import type { Activity, ConversationEvent, FailureKind, Profile, ServerFrame, TabFrame, Workspace } from '../src/lib/protocol'

const workspace: Workspace = {
  project: { id: 'loja', name: 'loja', path: '~/loja' },
  projects: [{ id: 'loja', name: 'loja', path: '~/loja', conversations: 1 }],
  models: { claude: ['opus'], codex: ['gpt'] },
  agents: [
    { id: 'nina', name: 'Nina', role: 'Escreve', engine: 'claude', model: 'opus', shape: 'domes', color: 'orange' },
    { id: 'ivo', name: 'Ivo', role: 'Revisa', engine: 'codex', model: 'gpt', shape: 'leaf', color: 'green' },
    { id: 'tobias', name: 'Tobias', role: 'Integra', engine: 'codex', model: 'gpt', shape: 'pinwheel', color: 'blue', removed: true },
  ],
  conversations: [{ id: 'c1', title: 'Carrinho vazio', agentIds: ['nina', 'tobias'], latest: 'Ontem' }],
  requests: [],
  live: [],
}

type Sent<T extends TabFrame['type']> = TabFrame & { type: T }
type Reply = Extract<ServerFrame, { type: 'reply' }>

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

  /** Answers the next command of this kind, with what it asked for or why not. */
  async reply<T extends Exclude<TabFrame['type'], 'start'>>(type: T, answer: Partial<Reply> = {}): Promise<Sent<T>> {
    const frame = await this.next(type)
    this.send({ ...answer, type: 'reply', request: (frame as { request: number }).request })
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
  expect(start).toEqual({ type: 'start', run: 'first', projectId: 'loja', open: [{ id: 'c1', seq: seen }] })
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
  const dialog = page.getByRole('dialog', { name: 'Nova conversa' })
  await expect(dialog.getByRole('list', { name: 'Quem participa' }).getByRole('listitem')).toHaveText(['Nina'])
  const others = dialog.getByRole('combobox', { name: 'Adicionar agente' }).locator('option:not([hidden])')
  await expect(others).toHaveText(['Ivo', 'Criar agente…'])
})

test('a project with no agents shows the first steps, and the dialog can still make one', async ({ page }) => {
  const problems: string[] = []
  page.on('console', (one) => one.type() === 'error' && problems.push(one.text()))
  page.on('pageerror', (error) => problems.push(error.message))
  const server = await Server.on(page)
  await page.goto('/')
  await server.welcome({ ...workspace, agents: [], conversations: [] })
  await expect(page.getByRole('heading', { level: 1, name: 'Três escolhas e você já conversa' })).toBeVisible()
  await page.evaluate(() => (location.hash = '#/nova'))
  const dialog = page.getByRole('dialog', { name: 'Nova conversa' })
  await dialog.getByRole('textbox', { name: 'O que você precisa' }).fill('@')
  await page.keyboard.press('Enter')
  await expect(dialog).toBeVisible()
  await dialog.getByRole('button', { name: 'Criar agente' }).click()
  await expect(page.getByRole('textbox', { name: 'Nome' })).toBeVisible()
  expect(problems).toEqual([])
})

test('an agent is loaded from the server, saved, and a refusal is shown', async ({ page }) => {
  const server = await openConversation(page)
  await page.getByRole('link', { name: 'Agentes' }).click()
  const profile: Profile = {
    name: 'Nina',
    role: 'Escreve',
    instructions: 'Leia antes.',
    engine: 'claude',
    model: 'opus',
    shape: 'domes',
    color: 'orange',
    autonomy: 'ask',
    tools: { files: true, commands: false, web: false, connectors: ['github'] },
  }
  expect(await server.reply('profile', { profile })).toMatchObject({ agentId: 'nina' })
  const connectors = [{ id: 'github', name: 'GitHub', address: 'https://x', on: true }]
  const backup = { days: [], folder: '~', copies: [] }
  await server.reply('settings', { settings: { engines: [], connectors, secrets: [], backup, sessions: [] } })
  await expect(page.getByRole('switch', { name: /GitHub/ })).toBeChecked()
  await expect(page.getByRole('textbox', { name: 'Instruções' })).toHaveValue('Leia antes.')
  await page.getByRole('switch', { name: /Rodar comandos/ }).check()
  await page.getByRole('button', { name: 'Salvar' }).click()
  const sent = await server.reply('updateAgent', { error: 'the name is in use', reason: 'taken' })
  // What the screen does not show goes back untouched.
  expect(sent).toMatchObject({ agentId: 'nina', profile: { ...profile, tools: { ...profile.tools, commands: true } } })
  await expect(page.getByRole('alert')).toHaveText('Não deu para salvar. Este nome já está em uso.')
  await page.getByRole('button', { name: 'Salvar' }).click()
  await server.reply('updateAgent')
  await expect(page.getByText('Salvo', { exact: true })).toBeVisible()
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test('a request for permission and its step are written by the screen, and the answer goes by its id', async ({ page }) => {
  const server = await openConversation(page)
  server.tell({ type: 'message', conversationId: 'c1', message: { id: 'r1', agentId: 'nina', at: Date.now(), text: 'Vou enviar.' } })
  server.tell({ type: 'step', conversationId: 'c1', messageId: 'r1', step: { id: 's1', kind: 'edit', target: 'a.rs', status: 'running' } })
  await expect(page.getByRole('listitem').filter({ hasText: 'Mudando a.rs' })).toBeVisible()
  server.tell({ type: 'step', conversationId: 'c1', messageId: 'r1', step: { id: 's1', kind: 'edit', target: 'a.rs', status: 'done' } })
  await expect(page.getByRole('listitem').filter({ hasText: 'Mudou a.rs' })).toBeVisible()

  const approval = { id: 'a1', kind: 'command' as const, target: 'git push', command: 'git push origin main', expiresAt: Date.now() + 60_000 }
  server.tell({ type: 'approval', conversationId: 'c1', messageId: 'r1', approval })
  const card = page.getByRole('region', { name: 'Nina quer rodar um comando' })
  await expect(card).toContainText('git push origin main')
  await card.getByRole('button', { name: 'Recusar' }).click()
  expect(await server.reply('answer', { error: 'broken', reason: 'server' })).toMatchObject({ approvalId: 'a1', answer: 'refuse' })
  await expect(card.getByRole('alert')).toHaveText('O servidor não conseguiu fazer isso.')
  await card.getByRole('button', { name: 'Autorizar' }).click()
  await server.reply('answer')
  server.tell({ type: 'approval', conversationId: 'c1', messageId: 'r1', approval: { ...approval, answer: 'once' } })
  await expect(card.getByRole('button', { name: 'Autorizado' })).toBeVisible()
  await expect(card).toHaveCount(0)
})

test('a message the server refuses comes back to the field with the reason', async ({ page }) => {
  const server = await openConversation(page)
  await composer(page).fill('Veja o carrinho')
  await composer(page).press('Enter')
  await server.reply('send', { error: 'gone', reason: 'missing' })
  await expect(page.getByRole('alert')).toHaveText('Não foi enviado. Isso não existe mais.')
  await expect(composer(page)).toHaveValue('Veja o carrinho')
  await expect(page.locator('article')).toHaveCount(1)
})

test('a conversation the server refuses to start reopens what was typed', async ({ page }) => {
  const server = await openConversation(page)
  await page.getByRole('link', { name: 'Nova conversa' }).click()
  const dialog = page.getByRole('dialog', { name: 'Nova conversa' })
  await dialog.getByRole('textbox', { name: 'O que você precisa' }).fill('Desenha o login')
  await page.keyboard.press('Enter')
  await server.reply('create', { error: 'no', reason: 'server' })
  await expect(dialog.getByRole('alert')).toContainText('A conversa não começou.')
  await expect(dialog.getByRole('textbox', { name: 'O que você precisa' })).toHaveValue('Desenha o login')
})

test('a request answered in another tab leaves the list, without taking the focus away', async ({ page }) => {
  const approval = { id: 'a1', kind: 'edit' as const, target: 'a.rs', expiresAt: Date.now() + 600_000 }
  const at = { conversationId: 'c1', projectId: 'loja', title: 'Carrinho vazio', messageId: 'r1', agentId: 'nina', at: Date.now() }
  const server = await Server.on(page)
  await page.goto('/#/pedidos')
  await server.welcome({ ...workspace, requests: [{ ...at, approval }, { ...at, approval: { ...approval, id: 'a2', target: 'b.rs' } }] })
  await server.reply('answered', { answered: [] })
  const cards = page.getByRole('article', { name: 'Mudar um arquivo' })
  await expect(cards).toHaveCount(2)
  await cards.first().getByRole('button', { name: 'Autorizar' }).focus()
  server.send({ type: 'workspace', workspace: { ...workspace, requests: [{ ...at, approval: { ...approval, id: 'a2', target: 'b.rs' } }] } })
  await server.reply('answered', { answered: [{ ...at, approval: { ...approval, answer: 'once' }, answeredAt: Date.now() }] })
  await expect(cards).toHaveCount(1)
  await expect(cards.getByRole('button', { name: 'Autorizar' })).toBeFocused()
  await expect(page.getByRole('heading', { level: 1, name: 'Um pedido espera você' })).toBeVisible()
})
