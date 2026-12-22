import { expect, test, type Page, type WebSocketRoute } from '@playwright/test'
import { openNewConversation } from './organize'
import { emptySettings } from '../src/lib/demo/settings'
import type { Activity, ConversationEvent, FailureKind, Profile, ServerFrame, TabFrame, Workspace } from '../src/lib/protocol'
import { problemsOf } from './problems'

const workspace: Workspace = {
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

const composer = (page: Page) => page.getByRole('textbox', { name: 'Peça, anote ou pergunte' })

async function openConversation(page: Page): Promise<Server> {
  const server = await Server.on(page)
  await page.goto('/#/conversas')
  expect(await server.welcome()).toEqual({ type: 'start', zone: expect.any(String), open: [] })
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
  expect(start).toEqual({ type: 'start', run: 'first', projectId: 'loja', zone: expect.any(String), open: [{ id: 'c1', seq: seen }] })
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
  await openNewConversation(page)
  const dialog = page.getByRole('dialog', { name: 'Nova conversa' })
  await expect(dialog.getByRole('list', { name: 'Quem participa' }).getByRole('listitem')).toHaveText(['Nina'])
  const others = dialog.getByRole('combobox', { name: 'Adicionar bot' }).locator('option:not([hidden])')
  await expect(others).toHaveText(['Ivo', 'Criar bot…'])
})

test('a project with no agents shows the first steps, and the dialog can still make one', async ({ page }) => {
  const problems = problemsOf(page)
  const server = await Server.on(page)
  await page.goto('/')
  await server.welcome({ ...workspace, agents: [], conversations: [] })
  await expect(page.getByRole('heading', { level: 1, name: 'Quem vai estar com você?' })).toBeVisible()
  await page.evaluate(() => (location.hash = '#/nova'))
  const dialog = page.getByRole('dialog', { name: 'Nova conversa' })
  await dialog.getByRole('textbox', { name: 'O que você precisa' }).fill('@')
  await page.keyboard.press('Enter')
  await expect(dialog).toBeVisible()
  await dialog.getByRole('button', { name: 'Criar bot' }).click()
  await expect(page.getByRole('textbox', { name: 'Nome' })).toBeVisible()
  expect(problems).toEqual([])
})

test('an agent is loaded from the server, saved, and a refusal is shown', async ({ page }) => {
  const server = await openConversation(page)
  server.send({ type: 'workspace', workspace: { ...workspace, modes: [{ personId: 'owner', advanced: true }] } })
  await page.evaluate(() => (location.hash = '#/agentes'))
  const profile: Profile = {
    name: 'Nina',
    role: 'Escreve',
    instructions: 'Leia antes.',
    engine: 'claude',
    model: 'opus',
    shape: 'arch',
    color: 'orange',
    autonomy: 'ask',
    team: { delegates: false, calls: [], depth: 3 },
    tools: { files: true, commands: false, web: false, browser: false, connectors: ['github'], skills: [] },
  }
  expect(await server.reply('profile', { profile })).toMatchObject({ agentId: 'nina' })
  const connectors = [{ id: 'github', name: 'GitHub', address: 'https://x', on: true }]
  const backup = { days: [], folder: '~', copies: [] }
  await server.reply('settings', { settings: { engines: [], accounts: [], providers: [], choices: { autoSwitch: false, autoWait: false }, connectors, secrets: [], backup, sessions: [], terminal: { on: true, needsCode: false }, notices: emptySettings.notices } })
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

test('the page of a bot asks nothing about engines until everything is shown', async ({ page }) => {
  const server = await openConversation(page)
  await page.evaluate(() => (location.hash = '#/agentes/nina'))
  const bot = workspace.agents[0]
  await server.reply('profile', {
    profile: { ...bot, instructions: 'Leia antes.', autonomy: 'ask', team: { delegates: false, calls: [], depth: 3 }, tools: { files: true, commands: true, web: false, browser: false, connectors: [], skills: [] } } as Profile,
  })
  await expect(page.getByRole('textbox', { name: 'O que faz' })).toHaveValue('Leia antes.')
  await expect(page.getByRole('switch', { name: /Abrir páginas/ })).toBeVisible()
  await expect(page.getByRole('switch', { name: /Rodar comandos/ })).toHaveCount(0)
  await expect(page.getByRole('heading', { name: 'Modelo' })).toHaveCount(0)
})

/** Drops or pastes a small file on an element, as the system would. */
async function give(page: Page, how: 'drop' | 'paste', name: string): Promise<void> {
  const data = await page.evaluateHandle((name) => {
    const transfer = new DataTransfer()
    transfer.items.add(new File(['conteudo'], name, { type: 'text/plain' }))
    return transfer
  }, name)
  if (how === 'drop') await page.locator('main').dispatchEvent('drop', { dataTransfer: data })
  // Playwright makes no clipboard events of its own.
  else await composer(page).evaluate((field, clipboardData) => field.dispatchEvent(new ClipboardEvent('paste', { clipboardData, bubbles: true })), data)
}

test('files dropped or pasted are sent, refusals are told, and the list removes', async ({ page }) => {
  const sent: string[] = []
  await page.route('**/files?*', async (route) => {
    const name = new URL(route.request().url()).searchParams.get('name') ?? ''
    sent.push(name)
    await route.fulfill({ status: name === 'cheio.txt' ? 507 : 201, json: {} })
  })
  const server = await openConversation(page)

  await give(page, 'drop', 'nota.txt')
  await give(page, 'paste', 'cheio.txt')
  await expect(page.getByRole('alert')).toHaveText('Sem espaço no disco.')
  expect(sent).toEqual(['nota.txt', 'cheio.txt'])
  await page.getByRole('button', { name: 'Tirar cheio.txt' }).click()
  await expect(page.getByRole('alert')).toHaveCount(0)

  server.tell({ type: 'attachments', conversationId: 'c1', attachments: [{ id: 'a1', name: 'nota.txt', bytes: 8, kind: 'text' }] })
  await expect(page.getByRole('link', { name: 'nota.txt' })).toHaveAttribute('href', '/files/a1')
  await page.getByRole('button', { name: 'Tirar nota.txt' }).click()
  expect(await server.reply('removeAttachment')).toMatchObject({ conversationId: 'c1', id: 'a1' })
})

test('a conversation is renamed and deleted by command, and leaves when the server says', async ({ page }) => {
  const server = await openConversation(page)
  const more = page.getByRole('button', { name: 'Mais opções' })
  await more.click()
  await page.getByRole('button', { name: 'Mudar o nome' }).click()
  await page.getByRole('textbox', { name: 'Nome' }).fill('Carrinho cheio')
  await page.keyboard.press('Enter')
  expect(await server.next('renameConversation')).toMatchObject({ conversationId: 'c1', title: 'Carrinho cheio' })
  server.tell({ type: 'title', conversationId: 'c1', title: 'Carrinho cheio' })
  await expect(page.getByRole('heading', { level: 1, name: 'Carrinho cheio' })).toBeVisible()

  await more.click()
  await page.getByRole('button', { name: 'Apagar conversa' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Apagar', exact: true }).click()
  expect(await server.next('removeConversation')).toMatchObject({ conversationId: 'c1' })
  server.tell({ type: 'removed', conversationId: 'c1' })
  server.send({ type: 'workspace', workspace: { ...workspace, conversations: [] } })
  await expect(page.getByRole('heading', { level: 1, name: 'Carrinho cheio' })).toHaveCount(0)
  await expect(page.getByText('Mensagem antiga.')).toHaveCount(0)
})

test('changes show what was renamed, deleted and not opened, and the whole file on request', async ({ page }) => {
  const server = await openConversation(page)
  const lines = [{ number: 1, kind: 'added', text: 'linha nova' }] as const
  server.tell({
    type: 'changes',
    conversationId: 'c1',
    changes: {
      agentId: 'nina',
      branch: 'main',
      files: [
        { path: 'novo.rs', from: 'velho.rs', added: 1, removed: 0, lines: [...lines] },
        { path: 'foto.png', added: 0, removed: 0, deleted: true, opaque: true, lines: [] },
      ],
    },
  })
  // In the simple mode, what was changed is among the results, and opens the same drawer.
  await page.getByRole('region', { name: 'Resultados' }).getByRole('button').first().click()
  const drawer = page.getByRole('dialog', { name: 'Mudanças de Nina' })
  await expect(drawer.getByText('(antes velho.rs)')).toBeVisible()
  await expect(drawer.getByText('apagado')).toBeVisible()
  await expect(drawer.getByText('Binário ou grande demais: não é aberto')).toBeVisible()
  await expect(drawer.getByRole('button', { name: 'Autorizar envio' })).toHaveCount(0)

  await drawer.getByRole('radio', { name: 'Arquivo inteiro' }).check()
  const whole = await server.reply('wholeFile', { lines: [{ number: 1, kind: 'same', text: 'o arquivo todo' }] })
  expect(whole).toMatchObject({ conversationId: 'c1', path: 'novo.rs' })
  await expect(drawer.getByText('o arquivo todo')).toBeVisible()

  server.tell({ type: 'changes', conversationId: 'c1' })
  await expect(drawer).toHaveCount(0)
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

test('two requests in one conversation are answered together, and what was cut is read first', async ({ page }) => {
  const server = await openConversation(page)
  const first = { id: 'a1', kind: 'command' as const, target: 'git push', command: 'git push origin main', expiresAt: Date.now() + 60_000 }
  const second = { ...first, id: 'a2', command: `rm -r ${'uma-pasta-de-nome-bem-comprido/'.repeat(8)}` }
  const at = { conversationId: 'c1', projectId: 'loja', title: 'Carrinho vazio', messageId: 'r1', agentId: 'nina', at: Date.now() }
  server.tell({ type: 'message', conversationId: 'c1', message: { id: 'r1', agentId: 'nina', at: Date.now(), text: 'Posso?' } })
  server.tell({ type: 'approval', conversationId: 'c1', messageId: 'r1', approval: first })
  server.tell({ type: 'approval', conversationId: 'c1', messageId: 'r1', approval: second })
  const waiting = (...approvals: (typeof first)[]) =>
    server.send({ type: 'workspace', workspace: { ...workspace, requests: approvals.map((approval) => ({ ...at, approval })) } })
  waiting(first, second)

  const joined = page.getByRole('group', { name: '2 pedidos esperam você' })
  const card = page.getByRole('region', { name: 'Nina quer rodar um comando' })
  await expect(joined.getByRole('listitem')).toHaveCount(2)
  await expect(card).toHaveCount(0)
  await expect(joined.getByRole('button', { name: 'Autorizar', exact: true })).toHaveCount(1)
  await expect(joined.getByRole('button', { name: 'Sim para os 2' })).toHaveCount(0)
  await joined.getByRole('button', { name: 'Ler tudo antes' }).click()
  await expect(joined).toContainText(second.command)

  await joined.getByRole('button', { name: 'Sim para os 2' }).click()
  expect(await server.reply('answer')).toMatchObject({ approvalId: 'a1', answer: 'once' })
  expect(await server.reply('answer', { error: 'broken', reason: 'server' })).toMatchObject({ approvalId: 'a2', answer: 'once' })
  await expect(joined.getByRole('alert')).toHaveText('O servidor não conseguiu fazer isso.')

  // The one left goes back to its message, with the focus on it and not on its yes.
  waiting(second)
  await expect(joined).toHaveCount(0)
  await expect(card).toContainText('uma-pasta-de-nome-bem-comprido')
  await expect(page.locator('#message-r1')).toBeFocused()
})

test('each of the joined requests can be refused by itself', async ({ page }) => {
  const server = await openConversation(page)
  const asked = (id: string, agentId: string, target: string) => ({
    conversationId: 'c1',
    projectId: 'loja',
    title: 'Carrinho vazio',
    messageId: `r-${id}`,
    agentId,
    at: Date.now(),
    approval: { id, kind: 'edit' as const, target, expiresAt: Date.now() + 60_000 },
  })
  server.send({ type: 'workspace', workspace: { ...workspace, requests: [asked('a1', 'nina', 'a.rs'), asked('a2', 'ivo', 'b.rs'), asked('a3', 'ivo', 'c.rs')] } })
  const line = page.getByRole('listitem', { name: 'Mudar um arquivo' })
  await line.filter({ hasText: 'b.rs' }).getByRole('button', { name: 'Não', exact: true }).click()
  expect(await server.reply('answer')).toMatchObject({ approvalId: 'a2', answer: 'refuse' })
  server.send({ type: 'workspace', workspace: { ...workspace, requests: [asked('a1', 'nina', 'a.rs'), asked('a3', 'ivo', 'c.rs')] } })
  await expect(line).toHaveCount(2)
  await expect(line.first().getByRole('button', { name: 'Não', exact: true })).toBeFocused()
  await page.getByRole('button', { name: 'Não para todos' }).click()
  expect(await server.reply('answer')).toMatchObject({ approvalId: 'a1', answer: 'refuse' })
  expect(await server.reply('answer')).toMatchObject({ approvalId: 'a3', answer: 'refuse' })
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
  await openNewConversation(page)
  const dialog = page.getByRole('dialog', { name: 'Nova conversa' })
  await dialog.getByRole('textbox', { name: 'O que você precisa' }).fill('Desenha o login')
  await page.keyboard.press('Enter')
  await server.reply('create', { error: 'no', reason: 'server' })
  await expect(dialog.getByRole('alert')).toContainText('A conversa não começou.')
  await expect(dialog.getByRole('textbox', { name: 'O que você precisa' })).toHaveValue('Desenha o login')
})

test('a request answered in another tab leaves the first screen, without taking the focus away', async ({ page }) => {
  const approval = { id: 'a1', kind: 'edit' as const, target: 'a.rs', expiresAt: Date.now() + 600_000 }
  const at = { conversationId: 'c1', projectId: 'loja', title: 'Carrinho vazio', messageId: 'r1', agentId: 'nina', at: Date.now() }
  const server = await Server.on(page)
  await page.goto('/')
  await server.welcome({ ...workspace, requests: [{ ...at, approval }, { ...at, approval: { ...approval, id: 'a2', target: 'b.rs' } }] })
  await server.reply('home', { home: { callsMe: '', ready: [], coming: [] } })
  const cards = page.getByRole('article', { name: 'Mudar um arquivo' })
  await expect(cards).toHaveCount(2)
  await cards.first().getByRole('button', { name: 'Não autorizar' }).focus()
  server.send({ type: 'workspace', workspace: { ...workspace, requests: [{ ...at, approval: { ...approval, id: 'a2', target: 'b.rs' } }] } })
  await server.reply('home', { home: { callsMe: '', ready: [], coming: [] } })
  await expect(cards).toHaveCount(1)
  await expect(cards.getByRole('button', { name: 'Não autorizar' })).toBeFocused()
  await expect(page.getByRole('status').filter({ hasText: 'Um espera você' })).toBeAttached()
})
