import AxeBuilder from '@axe-core/playwright'
import { expect, test, type Page } from '@playwright/test'
import { askApart, inMenu, nameButton, openModels } from './conversationMenu'
import { Server, workspace } from './imitated'
import { problemsOf } from './problems'
import { composer, say } from './steer'
import { makeTable } from './tables'
import { chooseIn, messageOf } from './talk'

const phone = { width: 390, height: 844 }

async function open(page: Page, conversation = 'dentista') {
  await page.goto(`/?scene=inside#/conversa/${conversation}`)
  await expect(page.locator('article').first()).toBeVisible()
}

const menuOf = (page: Page) => page.locator('[popover]:popover-open').first()
const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()
/** No fault that a machine can find in what is on the screen. */
const clean = async (page: Page) => expect((await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa']).analyze()).violations).toEqual([])

test('the name opens the subjects by keyboard, and all of them have a page with a search', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  await nameButton(page).press('Enter')
  const menu = menuOf(page)
  await expect(menu.getByRole('link', { name: 'Dentista da Bia' })).toHaveAttribute('aria-current', 'true')
  await expect(menu.getByRole('link', { name: 'Festa da escola Novidade' })).toBeVisible()
  await clean(page)
  await page.keyboard.press('Escape')
  await expect(menuOf(page)).toHaveCount(0)
  await expect(nameButton(page)).toBeFocused()

  await nameButton(page).click()
  await menuOf(page).getByRole('link', { name: 'Todos os assuntos 5' }).click()
  await expect(page.getByRole('heading', { name: 'Assuntos', level: 1 })).toBeVisible()
  await page.getByRole('searchbox', { name: 'Buscar' }).fill('carro')
  // The list of the app bar names the conversations too.
  const found = (name: RegExp) => page.getByRole('main').getByRole('link', { name })
  await expect(found(/Revisão do carro/)).toBeVisible()
  await expect(found(/Férias de julho/)).toHaveCount(0)
  await clean(page)
  await found(/Revisão do carro/).click()
  await expect(nameButton(page)).toHaveText('Revisão do carro')
  expect(problems).toEqual([])
})

test('a conversation with several bots has no menu under its name', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  await expect(page.locator('article').first()).toBeVisible()
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
  await expect(nameButton(page)).toHaveCount(0)
})

test('another model is picked beside the menu, holds, and the conversation says so', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  const models = await openModels(page)
  await expect(models.getByRole('radio', { name: /^Sonnet/ })).toBeChecked()
  await expect(models.getByRole('radio', { name: 'Médio' })).toBeChecked()
  await clean(page)

  // How much it thinks is kept, and is not said in the conversation.
  await models.getByRole('radio', { name: 'Alto' }).check()
  await models.getByRole('radio', { name: /^Opus/ }).check()
  await expect(page.getByText('Nina agora usa')).toHaveCount(1)
  await expect(page.getByRole('button', { name: 'Modelo Opus, alto' })).toBeVisible()
  await expect(models.getByRole('radio', { name: 'Alto' })).toBeChecked()

  await page.keyboard.press('Escape')
  await expect(models).toBeHidden()
  await page.keyboard.press('Escape')
  await expect(menuOf(page)).toHaveCount(0)
  expect(problems).toEqual([])
})

test('how hard a bot works is picked on a ruler, and another model says when it cannot', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  const models = await openModels(page)
  await models.getByRole('radio', { name: 'Máximo' }).check()
  await expect(page.getByRole('button', { name: 'Modelo Sonnet, máximo' })).toBeVisible()
  await expect(models.getByText('Leva mais tempo e consome bem mais.')).toBeVisible()

  await models.getByRole('button', { name: 'Outros modelos 2' }).click()
  await models.getByRole('radio', { name: /^Opus 4.6/ }).check()
  await expect(models.getByRole('status')).toHaveText('Opus 4.6 não tem Máximo. Ficou em Médio.')
  await expect(page.getByRole('button', { name: 'Modelo Opus 4.6, médio' })).toBeVisible()

  // A way of working is turned on in its own row, works at the highest level and is left again.
  await models.getByRole('radio', { name: 'Codex' }).check()
  await models.getByRole('radio', { name: /^GPT-5.6 Sol/ }).check()
  await models.getByRole('switch', { name: /^Ultra/ }).check()
  await expect(models.getByRole('radio', { name: 'Máximo' })).toBeChecked()
  await expect(page.getByRole('button', { name: 'Modelo GPT-5.6 Sol, ultra' })).toBeVisible()
  await clean(page)
  await models.getByRole('switch', { name: /^Ultra/ }).uncheck()
  await expect(page.getByRole('button', { name: 'Modelo GPT-5.6 Sol, máximo' })).toBeVisible()
  expect(problems).toEqual([])
})

test.describe('by touch', () => {
  test.use({ viewport: phone, hasTouch: true })

  test('the models come on a sheet of their own', async ({ page }) => {
    const problems = problemsOf(page)
    await open(page)
    await nameButton(page).tap()
    await page.getByRole('button', { name: 'Modelo Sonnet' }).tap()
    const models = page.getByRole('dialog', { name: 'Modelo de Nina' })
    await expect(menuOf(page)).toHaveCount(0)
    await clean(page)
    await models.getByRole('radio', { name: 'Codex' }).check()
    await models.getByRole('radio', { name: /^GPT-5.6 Luna/ }).check()
    await models.getByRole('button', { name: 'Fechar' }).tap()
    await expect(models).toHaveCount(0)
    await expect(page.getByText('Nina agora usa')).toBeVisible()
    expect(problems).toEqual([])
  })
})

test('a skill goes with one message only, and the room of the conversation is told', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  await press(page, 'Anexar arquivo')
  await press(page, 'Usar habilidade ou app')
  const picker = page.getByRole('dialog', { name: 'Usar habilidade ou app' })
  await picker.getByRole('searchbox', { name: 'Buscar' }).fill('tradu')
  await picker.getByRole('button', { name: /^Traduzir/ }).click()
  await clean(page)
  await picker.getByRole('button', { name: 'Usar nesta mensagem' }).click()
  await expect(page.getByRole('button', { name: 'Remover Traduzir' })).toBeVisible()
  await composer(page).fill('Passe o recado para o inglês')
  await composer(page).press('Enter')
  await expect(page.locator('article').filter({ hasText: 'Passe o recado para o inglês' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Remover Traduzir' })).toHaveCount(0)

  await press(page, 'Anexar arquivo')
  await page.getByRole('button', { name: /^Espaço da conversa/ }).click()
  const room = page.getByRole('dialog', { name: '25% usado' })
  await expect(room.getByText('Nina ainda lê tudo daqui')).toBeVisible()
  // Its text is checked for contrast once it has come in whole.
  await room.evaluate((dialog) => Promise.all(dialog.getAnimations().map(({ finished }) => finished)))
  await clean(page)
  await room.getByRole('button', { name: 'Resumir agora' }).click()
  await expect(room.getByRole('status')).toHaveText('O resumo será feito assim que possível.')
  expect(problems).toEqual([])
})

test('a message is pinned from its menu, listed, found again and let go', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  await chooseIn(page, messageOf(page, 'd2'), 'Fixar')
  await messageOf(page, 'd3').hover()
  await messageOf(page, 'd3').getByRole('button', { name: 'Opções do que você disse' }).click()
  await press(page, 'Fixar')

  await inMenu(page, /^Mensagens fixadas/)
  await expect(page.getByRole('heading', { name: 'Fixadas', level: 1 })).toBeVisible()
  const pins = page.getByRole('main').getByRole('listitem')
  await expect(pins).toHaveCount(5)
  await clean(page)
  await pins.first().getByRole('button', { name: 'Desafixar' }).click()
  await expect(pins).toHaveCount(4)
  await pins.filter({ hasText: 'Levar a carteirinha' }).getByRole('link', { name: 'Ver na conversa' }).click()
  await expect(messageOf(page, 'y2')).toBeInViewport()
  expect(problems).toEqual([])
})

test('a question apart stays out of the conversation until it is put there', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  const before = await page.locator('article').count()
  // Two at once, each with its own answer.
  const aside = await askApart(page, 'Ela atende por convênio?', 'A consulta é cobrada?')
  await expect(aside.getByRole('button', { name: 'Incluir na conversa' })).toHaveCount(2)
  await expect(page.locator('article')).toHaveCount(before)
  await clean(page)
  await aside.getByRole('button', { name: 'Incluir na conversa' }).first().click()
  await expect(aside.getByRole('button', { name: 'Está na conversa' })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.locator('article')).toHaveCount(before + 2)
  expect(problems).toEqual([])
})

test('the details of a bot lead to what it knows and holds to', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  await nameButton(page).click()
  await press(page, 'Detalhes de Nina')
  await expect(page.getByRole('button', { name: 'Modelo Sonnet' })).toBeVisible()
  await clean(page)

  await page.getByRole('button', { name: 'Avisar sobre Somente aprovações' }).click()
  const notice = page.getByRole('dialog', { name: 'Avisar sobre' })
  await notice.getByRole('radio', { name: 'Nada' }).check()
  await notice.getByRole('button', { name: 'Salvar' }).click()
  await expect(page.getByRole('button', { name: 'Avisar sobre Nada' })).toBeVisible()

  await page.getByRole('button', { name: 'Pastas Só Documentos' }).click()
  const folders = page.getByRole('dialog', { name: 'Pastas que o bot vê' })
  await folders.getByRole('combobox', { name: 'Caminho da pasta' }).fill('~/Fotos')
  await folders.getByRole('button', { name: 'Salvar' }).click()
  await expect(page.getByRole('button', { name: 'Pastas Só 2 pastas' })).toBeVisible()

  await page.getByRole('button', { name: 'Modelo Sonnet' }).click()
  await page.getByRole('dialog', { name: 'Modelo de Nina' }).getByRole('radio', { name: /^Haiku/ }).check()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('button', { name: 'Modelo Haiku' })).toBeVisible()
  await expect(page.getByText('Nina agora usa')).toBeVisible()
  expect(problems).toEqual([])
})

test('a table of a bot is read, gets a row and a new table is made', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=inside#/tabelas/nina')
  await expect(page.getByRole('heading', { name: 'Tabelas', level: 1 })).toBeVisible()
  await clean(page)
  await page.getByRole('link', { name: /Gastos da casa/ }).click()
  await expect(page.getByRole('cell', { name: 'Internet' })).toBeVisible()
  await press(page, 'Adicionar linha')
  const row = page.getByRole('dialog', { name: 'Nova linha' })
  await row.getByRole('textbox', { name: 'Conta' }).fill('Água — “março” ç')
  await row.getByRole('textbox', { name: 'Valor' }).fill('80,50')
  await row.getByRole('button', { name: 'Salvar' }).click()
  await expect(page.getByRole('cell', { name: 'Água — “março” ç' })).toBeVisible()
  await expect(page.getByRole('cell', { name: /80,50/ })).toBeVisible()
  await clean(page)

  await page.getByRole('link', { name: 'Voltar' }).click()
  await makeTable(page, 'Vacinas', 'Vacina')
  await expect(page.getByRole('heading', { name: 'Vacinas', level: 1 })).toBeVisible()
  await expect(page.getByText('Nenhuma linha ainda.')).toBeVisible()
  expect(problems).toEqual([])
})

const alone = { ...workspace, conversations: [{ id: 'c1', title: 'Carrinho vazio', agentIds: ['nina'], latest: 'Ontem' }] }

/** Opens a conversation of one bot on a server the test speaks for. */
async function withOne(page: Page): Promise<Server> {
  const server = await Server.on(page)
  await page.goto('/#/conversas')
  await server.welcome(alone)
  await page.goto('/#/conversa/c1')
  await server.next('open')
  server.tell({
    type: 'conversation',
    conversation: { id: 'c1', title: 'Carrinho vazio', agentIds: ['nina'], messages: [], hasOlder: false, activities: [] },
  })
  return server
}

test('a question apart cut by the network is sent again and answered once', async ({ page }) => {
  const server = await withOne(page)
  const aside = await askApart(page, 'E amanhã?')
  const asked = await server.next('askApart')
  await server.drop()
  await server.welcome(alone)
  const again = await server.reply('askApart', { aside: { agentId: 'nina', text: 'Amanhã também.' } })
  expect(again.id).toBe(asked.id)
  await expect(aside.getByText('Amanhã também.')).toBeVisible()
  await expect(aside.getByRole('button', { name: 'Incluir na conversa' })).toHaveCount(1)
})

test('a conversation that keeps nothing has no name to open and nothing to pin', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still#/sobre')
  await press(page, 'Começar uma')
  await say(page, 'Que presente surpresa posso dar para o Caio?')
  await expect(page.locator('article')).toHaveCount(2)
  await expect(nameButton(page)).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Opções do que você disse' })).toHaveCount(0)
  // What is happening now, beside it, has a field of its own.
  await page.getByRole('main').getByRole('button', { name: 'Anexar arquivo' }).click()
  await expect(page.getByRole('button', { name: 'Usar habilidade ou app' })).toBeVisible()
  expect(problems).toEqual([])
})

test('the details of a bot close when it is removed elsewhere', async ({ page }) => {
  const server = await withOne(page)
  await nameButton(page).click()
  await press(page, 'Detalhes de Nina')
  await expect(page.getByRole('link', { name: 'Avançado' })).toBeVisible()
  server.send({ type: 'workspace', workspace: { ...workspace, agents: workspace.agents.map((agent) => (agent.id === 'nina' ? { ...agent, removed: true } : agent)) } })
  await expect(page.getByRole('link', { name: 'Avançado' })).toHaveCount(0)
})
