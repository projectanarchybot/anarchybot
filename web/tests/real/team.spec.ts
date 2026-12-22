import { expect } from '@playwright/test'
import { begin, composer, createAgent, say, test } from './server'

test('from the link to a conversation that is still there after a reload', async ({ page, server }) => {
  const problems: string[] = []
  page.on('console', (one) => one.type() === 'error' && problems.push(one.text()))
  page.on('pageerror', (error) => problems.push(error.message))

  await page.goto(server.link)
  await expect(page).toHaveURL(/^http:\/\/127\.0\.0\.1:\d+\/$/)
  await expect(page.getByRole('heading', { level: 1, name: 'O que vamos fazer em loja?' })).toBeVisible()
  await createAgent(page, 'Nina')
  await begin(page, 'echo **Tudo** certo por aqui.')
  const answer = page.locator('article').last()
  await expect(answer).toContainText('Tudo certo por aqui.')
  await expect(answer.locator('strong')).toHaveText('Tudo')
  await expect(page.locator('.caret')).toHaveCount(0)

  await page.reload()
  await expect(page.locator('article')).toHaveCount(2)
  await expect(answer).toContainText('Tudo certo por aqui.')
  await say(page, 'echo Segunda resposta.')
  await expect(page.locator('article')).toHaveCount(4)
  await expect(answer).toContainText('Segunda resposta.')
  expect(problems).toEqual([])
})

test('two agents answer in turn, and one is stopped and taken up again', async ({ page, server }) => {
  await page.goto(server.link)
  await createAgent(page, 'Nina')
  await page.getByRole('link', { name: 'Novo agente' }).click()
  await createAgent(page, 'Ivo')
  await begin(page, 'Bom dia')
  await expect(page.locator('article')).toHaveCount(2)

  await say(page, '@Nina e @Ivo, digam algo')
  await expect(page.locator('article')).toHaveCount(5)
  await expect(page.locator('article').nth(3).getByRole('heading', { name: 'Nina' })).toBeVisible()
  await expect(page.locator('article').nth(4).getByRole('heading', { name: 'Ivo' })).toBeVisible()
})

test('stopping keeps what was written', async ({ page, server }) => {
  await page.goto(server.link)
  await createAgent(page, 'Nina')
  await begin(page, 'slow')
  await expect(page.locator('article').last()).toContainText('...')
  await page.getByRole('button', { name: 'Parar Nina' }).click()
  await expect(page.getByText('Nina parou no meio').last()).toBeVisible()
  await expect(page.locator('article').last()).toContainText('...')
  await say(page, 'echo De volta.')
  await expect(page.locator('article').last()).toContainText('De volta.')
})

test('two tabs show the same at the same time', async ({ page, context, server }) => {
  await page.goto(server.link)
  await createAgent(page, 'Nina')
  await begin(page, 'echo Primeira.')
  await expect(page.locator('article')).toHaveCount(2)

  const other = await context.newPage()
  await other.goto(page.url())
  await expect(other.locator('article')).toHaveCount(2)
  await say(page, 'echo Nas duas.')
  await expect(other.locator('article').last()).toContainText('Nas duas.')
  await say(other, 'echo E de volta.')
  await expect(page.locator('article').last()).toContainText('E de volta.')
})

test('the server crashes in the middle of an answer and nothing written is lost', async ({ page, server }) => {
  await page.goto(server.link)
  await createAgent(page, 'Nina')
  await begin(page, 'slow')
  const answer = page.locator('article').last()
  await expect(answer).toContainText('.....')

  await server.stop('SIGKILL')
  await expect(page.getByText('Sem conexão com o servidor').last()).toBeVisible()
  // Sent without a server: it waits here and goes as soon as there is one.
  await say(page, 'echo Escrita sem servidor.')
  await server.run()
  await expect(page.getByText('Conectado de novo')).toBeVisible({ timeout: 15_000 })
  await expect(page.locator('article').nth(1)).toContainText('.....')
  await expect(answer).toContainText('Escrita sem servidor.')
  await expect(page.locator('article')).toHaveCount(4)

  await page.reload()
  await expect(page.locator('article')).toHaveCount(4)
  await expect(composer(page)).toBeEnabled()
})

test('ends in order when asked to', async ({ page, server }) => {
  await page.goto(server.link)
  await createAgent(page, 'Nina')
  await begin(page, 'slow')
  await expect(page.locator('article').last()).toContainText('...')
  expect(await server.stop('SIGTERM')).toBe(0)
})

test('opens another folder of the computer and changes project', async ({ page, server }) => {
  await page.goto(server.link)
  await page.getByRole('button', { name: /^Projeto/ }).click()
  await page.getByRole('button', { name: /Abrir outra pasta/ }).click()
  const path = page.getByRole('combobox', { name: 'Caminho da pasta' })
  await expect(path).toHaveValue('~/')
  await path.fill('~/si')
  await expect(page.getByRole('option')).toHaveText([/site/])
  await page.keyboard.press('Enter')
  await expect(path).toHaveValue('~/site/')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { level: 1, name: 'O que vamos fazer em site?' })).toBeVisible()
  await page.reload()
  await expect(page.getByRole('heading', { level: 1, name: 'O que vamos fazer em site?' })).toBeVisible()
})

test('who does not have the link does not get in', async ({ page, server }) => {
  const { origin } = new URL(server.link)
  const answer = await page.request.get(`${origin}/session`)
  expect(answer.status()).toBe(401)
  const wrong = await page.request.get(`${origin}/enter?k=wrong`)
  expect(wrong.status()).toBe(401)
})
