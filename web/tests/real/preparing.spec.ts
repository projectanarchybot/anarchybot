import { expect } from '@playwright/test'
import { ACCOUNT, FIRST_BOT, heading, makeBot, pastAccount, press } from '../preparing'
import { bringIn, composer, enter, RealServer, test } from './server'
import { botCard } from '../arranged'

/** What asks programs of the computer, slow on a busy one: what is installed, and what starts with it. */
const BY_PROGRAMS = { timeout: 20_000 }

test('the preparing is where it was left, after closing and on a phone brought in', async ({ page, server, browser }) => {
  await page.goto(server.link)
  // The computer has an account already, so only the bot is asked for.
  await pastAccount(page)
  await page.reload()
  await expect(heading(page, FIRST_BOT)).toBeVisible()

  const context = await browser.newContext({ viewport: { width: 390, height: 844 } })
  const phone = await context.newPage()
  await phone.goto(new URL(server.link).origin)
  await expect(heading(phone, 'Entrar no anarchy')).toBeVisible()
  await phone.keyboard.type(server.code)
  await phone.keyboard.press('Enter')
  await expect(heading(phone, FIRST_BOT)).toBeVisible()

  // One goes back, and the other follows: what was skipped once is not skipped again.
  await press(page, 'Voltar')
  await expect(heading(phone, ACCOUNT)).toBeVisible()
  await page.reload()
  await expect(heading(page, ACCOUNT)).toBeVisible()

  // The name chosen in one is read in the other, and by nobody who has not entered.
  const written = 'Casa da Bia 🏡'
  await page.getByRole('textbox', { name: 'Nome do servidor' }).fill(written)
  await page.getByRole('textbox', { name: 'Nome do servidor' }).press('Enter')
  await expect(phone.getByRole('textbox', { name: 'Nome do servidor' })).toHaveValue(written)
  const stranger = await browser.newContext()
  const outside = await stranger.newPage()
  await outside.goto(new URL(server.link).origin)
  await expect(heading(outside, 'Entrar no anarchy')).toBeVisible()
  await expect(outside.locator('body')).not.toContainText(written)
  await stranger.close()

  await press(phone, 'Continuar')
  await expect(heading(page, FIRST_BOT)).toBeVisible()
  await press(page, 'Fazer depois')
  // Ending in one ends in all, on a home that says there is no bot yet.
  await expect(phone.getByText('Nenhum bot ainda').first()).toBeVisible()
  await context.close()
})

test('someone invited to a server with no bot goes straight to making theirs', async ({ page, server, browser }) => {
  await page.goto(server.link)
  await pastAccount(page)
  await press(page, 'Fazer depois')
  await page.evaluate(() => (location.hash = '#/configuracoes'))
  await page.getByRole('switch', { name: 'Modo avançado' }).check()
  const { bia, context } = await bringIn(page, browser)
  await expect(heading(bia, FIRST_BOT)).toBeVisible()
  await expect(bia.getByRole('button', { name: 'Voltar' })).toHaveCount(0)
  await makeBot(bia, 'Duda')
  await expect(bia.getByRole('navigation', { name: 'Conversas' }).getByRole('link', { name: /Duda/ })).toBeVisible()
  await context.close()
})

test('a server somebody already uses has nothing to prepare', async ({ page, server }) => {
  await enter(page, server)
  await expect(heading(page, FIRST_BOT).or(heading(page, ACCOUNT))).toBeVisible()
  await page.evaluate(() => (location.hash = '#/agentes/novo'))
  await page.getByRole('textbox', { name: 'Nome' }).fill('Nina')
  await page.getByRole('button', { name: 'Salvar' }).click()
  await expect(botCard(page, 'Nina')).toHaveAttribute('aria-current', 'page')
  await page.goto(new URL(server.link).origin)
  await expect(composer(page)).toBeVisible()
})

test('with neither program of an account, the question says what is missing and does not go on', async ({ page }) => {
  const server = await RealServer.start(undefined, { tools: false })
  try {
    await page.goto(server.link)
    await expect(page.getByRole('alert')).toHaveText('Para continuar, instale o Claude Code ou o Codex.', BY_PROGRAMS)
    await expect(page.getByRole('button', { name: 'Continuar' })).toBeDisabled()
    await expect(page.getByRole('main')).toContainText('npm install -g @anthropic-ai/claude-code')
  } finally {
    await server.remove()
  }
})

test('starting with the computer is turned on and off for real', async ({ page }) => {
  test.skip(!process.env.CI, 'it changes what the computer of whoever runs it starts')
  const server = await RealServer.start(undefined, { ownHome: true })
  try {
    await page.goto(server.link)
    await pastAccount(page)
    await press(page, 'Fazer depois')
    await page.evaluate(() => (location.hash = '#/configuracoes'))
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
