import { expect } from '@playwright/test'
import { heading, makeBot, press, toStep } from '../preparing'
import { bringIn, composer, enter, RealServer, test } from './server'
import { botCard } from '../arranged'

/** What asks programs of the computer, slow on a busy one: what is installed, and what starts with it. */
const BY_PROGRAMS = { timeout: 20_000 }

test('the preparing is where it was left, after closing and on a phone brought in', async ({ page, server, browser }) => {
  await page.goto(server.link)
  await toStep(page, 3)
  await page.reload()
  await expect(heading(page, 'De onde você vai usar?')).toBeVisible()

  const context = await browser.newContext({ viewport: { width: 390, height: 844 } })
  const phone = await context.newPage()
  await phone.goto(new URL(server.link).origin)
  await expect(heading(phone, 'Entrar no anarchy')).toBeVisible()
  await phone.keyboard.type(server.code)
  await phone.keyboard.press('Enter')
  await expect(heading(phone, 'De onde você vai usar?')).toBeVisible()

  // One goes on, and the other follows.
  await press(page, 'Continuar')
  await expect(heading(phone, 'Traga o seu celular')).toBeVisible()
  await press(phone, 'Fazer depois')
  await expect(heading(page, 'Deixe ele se cuidar')).toBeVisible()
  await press(page, 'Terminar')
  await expect(heading(phone, 'Seu servidor está pronto')).toBeVisible()
  await page.reload()
  await press(page, 'Entrar sem criar')
  // Ending in one ends in all, on a home that says there is no bot yet.
  await expect(phone.getByText('Nenhum bot ainda').first()).toBeVisible()
  await context.close()
})

test('someone invited to a server with no bot goes straight to making theirs', async ({ page, server, browser }) => {
  await page.goto(server.link)
  await toStep(page, 6)
  await press(page, 'Entrar sem criar')
  await page.evaluate(() => (location.hash = '#/configuracoes'))
  await page.getByRole('switch', { name: 'Modo avançado' }).check()
  const { bia, context } = await bringIn(page, browser)
  await expect(heading(bia, 'Crie o seu primeiro bot')).toBeVisible()
  await expect(bia.getByRole('button', { name: 'Voltar' })).toHaveCount(0)
  await makeBot(bia, 'Duda')
  await expect(bia.getByRole('navigation', { name: 'Conversas' }).getByRole('link', { name: /Duda/ })).toBeVisible()
  await context.close()
})

test('a server somebody already uses has nothing to prepare', async ({ page, server }) => {
  await enter(page, server)
  await expect(heading(page, 'Vamos preparar o seu servidor')).toBeVisible()
  await page.evaluate(() => (location.hash = '#/agentes/novo'))
  await page.getByRole('textbox', { name: 'Nome' }).fill('Nina')
  await page.getByRole('button', { name: 'Salvar' }).click()
  await expect(botCard(page, 'Nina')).toHaveAttribute('aria-current', 'page')
  await page.goto(new URL(server.link).origin)
  await expect(composer(page)).toBeVisible()
})

test('with neither program of an account, the check says what is missing and does not go on', async ({ page }) => {
  const server = await RealServer.start(undefined, { tools: false })
  try {
    await page.goto(server.link)
    await expect(page.getByRole('alert')).toHaveText('Para continuar, instale o Claude Code ou o Codex.', BY_PROGRAMS)
    await expect(page.getByRole('button', { name: 'Continuar' })).toBeDisabled()
    await press(page, 'Instalar o Claude Code')
    await expect(page.getByRole('dialog')).toContainText('npm install -g @anthropic-ai/claude-code')
  } finally {
    await server.remove()
  }
})

test('starting with the computer is turned on and off for real', async ({ page }) => {
  test.skip(!process.env.CI, 'it changes what the computer of whoever runs it starts')
  const server = await RealServer.start(undefined, { ownHome: true })
  try {
    await page.goto(server.link)
    await toStep(page, 5)
    const start = page.getByRole('switch', { name: 'Começar junto com o computador' })
    await expect(start).not.toBeChecked()
    await start.click()
    const asked = page.getByRole('dialog', { name: 'Começar junto com o computador?' })
    await asked.getByRole('textbox', { name: 'Código da janela do programa' }).fill(server.code)
    await asked.getByRole('button', { name: 'Ligar' }).click()
    await expect(start).toBeChecked(BY_PROGRAMS)
    // What is shown is what the computer says, asked anew.
    await page.reload()
    await expect(start).toBeChecked(BY_PROGRAMS)
    await start.click()
    await expect(start).not.toBeChecked(BY_PROGRAMS)
  } finally {
    await server.remove()
  }
})
