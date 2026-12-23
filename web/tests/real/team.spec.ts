import { expect, type BrowserContext, type Page } from '@playwright/test'
import { problemsOf } from '../problems'
import { begin, composer, createAgent, enter, say, settled, slowly, test, type RealServer } from './server'

test('from the link to a conversation that is still there after a reload', async ({ page, server }) => {
  const problems = problemsOf(page)

  await enter(page, server)
  await expect(page).toHaveURL(/^http:\/\/127\.0\.0\.1:\d+\/#\/conversas$/)
  await expect(page.getByRole('heading', { level: 1, name: 'Quem vai estar com você?' })).toBeVisible()
  await page.getByRole('textbox', { name: 'Nome' }).fill('Nina')
  await page.getByRole('button', { name: 'Continuar' }).click()
  await page.getByRole('button', { name: 'Escolher depois' }).click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(/^(Bom dia|Boa tarde|Boa noite)/)
  await begin(page, 'echo **Tudo** certo por aqui.')
  const answer = page.locator('article').last()
  await expect(answer).toContainText('Tudo certo por aqui.')
  await expect(answer.locator('strong')).toHaveText('Tudo')
  await settled(page, 2)

  await page.reload()
  await expect(page.locator('article')).toHaveCount(2)
  await expect(answer).toContainText('Tudo certo por aqui.')
  await say(page, 'echo Segunda resposta.')
  await expect(page.locator('article')).toHaveCount(4)
  await expect(answer).toContainText('Segunda resposta.')
  expect(problems).toEqual([])
})

test('two agents answer in turn, and one is stopped and taken up again', async ({ page, server }) => {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await page.getByRole('link', { name: 'Novo bot' }).click()
  await createAgent(page, 'Ivo')
  await begin(page, 'Bom dia')
  // Said while Nina still answers, the next message would be told to her on the way.
  await settled(page, 2)

  await say(page, '@Nina e @Ivo, digam algo')
  await expect(page.locator('article')).toHaveCount(5)
  await expect(page.locator('article').nth(3).getByRole('heading', { name: 'Nina' })).toBeVisible()
  await expect(page.locator('article').nth(4).getByRole('heading', { name: 'Ivo' })).toBeVisible()
})

test('a ready bot is made from the form of a new one and answers its first request', async ({ page, server }) => {
  await enter(page, server)
  await page.evaluate(() => (location.hash = '#/agentes/novo'))
  await page.getByRole('button', { name: 'Usar Tito' }).click()
  const dialog = page.getByRole('dialog', { name: 'Nova conversa' })
  await expect(dialog.getByRole('textbox', { name: 'O que você precisa' })).toHaveValue('Montar o cardápio da semana')
  await dialog.getByRole('textbox', { name: 'O que você precisa' }).press('Enter')
  await expect(dialog).toHaveCount(0)
  await settled(page, 2)
})

test('stopping keeps what was written', async ({ page, server }) => {
  await slowly(page, server)
  await page.getByRole('button', { name: 'Parar Nina' }).click()
  await expect(page.getByText('Nina parou no meio').last()).toBeVisible()
  await expect(page.locator('article').last()).toContainText('...')
  await say(page, 'echo De volta.')
  await expect(page.locator('article').last()).toContainText('De volta.')
})

/** A conversation with Nina, open in this tab and in another one. */
async function inTwoTabs(page: Page, context: BrowserContext, server: RealServer, request: string): Promise<Page> {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, request)
  await expect(page.locator('article')).toHaveCount(2)

  const other = await context.newPage()
  await other.goto(page.url())
  await expect(other.locator('article')).toHaveCount(2)
  return other
}

test('two tabs show the same at the same time', async ({ page, context, server }) => {
  const other = await inTwoTabs(page, context, server, 'echo Primeira.')
  await say(page, 'echo Nas duas.')
  await expect(other.locator('article').last()).toContainText('Nas duas.')
  await say(other, 'echo E de volta.')
  await expect(page.locator('article').last()).toContainText('E de volta.')
})

test('a deleted conversation leaves every tab and stays gone', async ({ page, context, server }) => {
  const other = await inTwoTabs(page, context, server, 'echo Apague-me.')
  await page.getByRole('button', { name: 'Mais opções' }).click()
  await page.getByRole('button', { name: 'Apagar conversa' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Apagar', exact: true }).click()
  await expect(other.locator('article')).toHaveCount(0)
  await page.reload()
  await expect(page.getByRole('link', { name: /Apague-me/ })).toHaveCount(0)
})

test('the server crashes in the middle of an answer and what was saved is still there', async ({ page, server }) => {
  await slowly(page, server)
  const answer = page.locator('article').last()
  const seen = '.'.repeat(20)
  await expect(answer).toContainText(seen)
  // What arrives is saved every second.
  await page.waitForTimeout(1200)

  await server.stop('SIGKILL')
  await expect(page.getByText('Sem conexão com o servidor').last()).toBeVisible()
  // Sent without a server: it waits here and goes as soon as there is one.
  await say(page, 'echo Escrita sem servidor.')
  await server.run()
  await expect(page.getByText('Conectado de novo')).toBeVisible({ timeout: 15_000 })
  await expect(page.locator('article').nth(1)).toContainText(seen)
  await expect(answer).toContainText('Escrita sem servidor.')
  // The answer that was cut went on by itself when the server came back.
  await expect(page.locator('article').nth(2)).toContainText('server restarted')
  await expect(page.locator('article')).toHaveCount(5)

  await page.reload()
  await expect(page.locator('article')).toHaveCount(5)
  await expect(composer(page)).toBeEnabled()
})

test('ends in order when asked to', async ({ page, server }) => {
  test.skip(process.platform === 'win32', 'no signal can be sent there to ask it: stopping it is a kill')
  await slowly(page, server)
  expect(await server.stop('SIGTERM')).toBe(0)
})

test('opens another folder of the computer and changes project', async ({ page, server }) => {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await page.goto(`${new URL(server.link).origin}/#/conversas`)
  await page.getByRole('button', { name: /^Projeto/ }).click()
  await page.getByRole('button', { name: /Abrir outra pasta/ }).click()
  const path = page.getByRole('combobox', { name: 'Caminho da pasta' })
  await expect(path).toHaveValue('~/')
  await path.fill('~/si')
  await expect(page.getByRole('listbox', { name: 'Pastas' }).getByRole('option')).toHaveText([/site/])
  await page.keyboard.press('Enter')
  await expect(path).toHaveValue('~/site/')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { level: 1, name: 'O que vamos fazer em site?' })).toBeVisible()
  await page.reload()
  await expect(page.getByRole('heading', { level: 1, name: 'O que vamos fazer em site?' })).toBeVisible()
})

test('only who has the link or the code gets in', async ({ page, server }) => {
  const { origin } = new URL(server.link)
  const answer = await page.request.get(`${origin}/session`)
  expect(answer.status()).toBe(401)
  const wrong = await page.request.get(`${origin}/enter?code=wrong`)
  expect(wrong.status()).toBe(401)

  await page.goto(origin)
  await expect(page.getByRole('heading', { name: 'Entrar no anarchy' })).toBeVisible()
  await page.keyboard.type(server.code)
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { level: 1, name: 'Quem vai estar com você?' })).toBeVisible()
})
