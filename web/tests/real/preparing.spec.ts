import { expect } from '@playwright/test'
import { heading, makeBot, press, toStep } from '../preparing'
import { composer, enter, RealServer, test } from './server'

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
  // Ending in one ends in all.
  await expect(composer(phone)).toBeVisible()
  await context.close()
})

test('someone invited to a server with no bot goes straight to making theirs', async ({ page, server, browser }) => {
  await page.goto(server.link)
  await toStep(page, 6)
  await press(page, 'Entrar sem criar')
  await page.evaluate(() => (location.hash = '#/configuracoes'))
  await page.getByRole('switch', { name: 'Modo avançado' }).check()
  await page.evaluate(() => (location.hash = '#/configuracoes/pessoas'))
  await page.getByRole('textbox', { name: 'Nome ou e-mail' }).fill('bia@exemplo.com')
  await page.getByRole('button', { name: 'Criar convite' }).click()
  const link = await page.locator('code', { hasText: '#invite=' }).textContent()

  const context = await browser.newContext()
  const bia = await context.newPage()
  await bia.goto(link ?? '')
  await bia.getByRole('textbox', { name: 'Nome' }).fill('Bia')
  await bia.getByRole('button', { name: 'Entrar' }).click()
  await expect(bia).not.toHaveURL(/invite/)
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
  await expect(page.getByRole('link', { name: 'Nina' })).toHaveAttribute('aria-current', 'page')
  await page.goto(`${new URL(server.link).origin}/#/conversas`)
  await expect(composer(page)).toBeVisible()
})

test('with neither program of an account, the check says what is missing and does not go on', async ({ page }) => {
  const server = await RealServer.start(undefined, { tools: false })
  try {
    await page.goto(server.link)
    await expect(page.getByRole('alert')).toHaveText('Para continuar, instale o Claude Code ou o Codex.')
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
    await expect(start).toBeChecked()
    // What is shown is what the computer says, asked anew.
    await page.reload()
    await expect(start).toBeChecked()
    await start.click()
    await expect(start).not.toBeChecked()
  } finally {
    await server.remove()
  }
})
