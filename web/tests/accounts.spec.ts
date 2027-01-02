import { expect, test, type Page } from '@playwright/test'
import { photographed } from './photos'
import { card, dialog } from './regions'

/** A tab away from the computer of the server; with `broken`, a program there no longer opens. */
async function open(page: Page, scene: 'signin' | 'broken' = 'signin') {
  await page.goto(`/?scene=${scene}#/configuracoes/modelos`)
  return card(page, 'Contas')
}

/** A row of the accounts, the first list of the card: the versions in use are listed below it. */
const row = (page: Page, name: string) => card(page, 'Contas').getByRole('list').first().getByRole('listitem').filter({ hasText: name })

const enterWork = (page: Page) => page.getByRole('button', { name: 'Entrar: Claude, Trabalho' }).click()

test('an account of Claude is signed in with the code of its page', async ({ page }) => {
  await open(page)
  await expect(row(page, 'Trabalho')).toContainText('Falta entrar')
  await enterWork(page)
  const entering = dialog(page, 'Entrar no Claude')
  const link = entering.getByRole('link', { name: 'Abrir claude.ai' })
  await expect(link).toHaveAttribute('href', 'https://claude.ai/oauth/authorize')
  await expect(link).toHaveAttribute('rel', 'noopener noreferrer')
  await entering.getByRole('textbox', { name: 'Cole aqui o código que o site mostrar' }).fill('abc123')
  await entering.getByRole('button', { name: 'Entrar', exact: true }).click()
  await expect(entering).toHaveCount(0)
  await expect(row(page, 'Trabalho')).toContainText('Entrou com a conta')
})

test('a code that no longer works is said, and the page is opened again', async ({ page }) => {
  await open(page)
  await enterWork(page)
  const entering = dialog(page, 'Entrar no Claude')
  await entering.getByRole('textbox').fill('velho')
  await page.keyboard.press('Enter')
  await expect(entering).toContainText('Este código não serve mais')
  await entering.getByRole('button', { name: 'Reabrir' }).click()
  await expect(entering.getByRole('textbox')).toHaveValue('')
  await entering.getByRole('button', { name: 'Fechar' }).click()
  await expect(entering).toHaveCount(0)
  await expect(row(page, 'Trabalho')).toContainText('Falta entrar')
})

test('Codex is installed and signed in, and its window closes by itself', async ({ page }) => {
  await open(page)
  await expect(row(page, 'Codex')).toContainText('Não instalado no servidor')
  await row(page, 'Codex').getByRole('button', { name: 'Instalar' }).click()
  const installing = dialog(page, 'Instalando o Codex')
  await expect(installing).toBeVisible()
  await expect(installing).toHaveCount(0)
  // Installing from the row was one touch: the sign-in opens by itself.
  const entering = dialog(page, 'Entrar no Codex')
  await expect(entering).toContainText('KD7F-4MQ2R')
  await expect(entering.getByRole('link', { name: 'Copiar código e abrir openai.com' })).toHaveAttribute('href', 'https://auth.openai.com/codex/device')
  await expect(entering).toHaveCount(0, { timeout: 15_000 })
  await expect(row(page, 'Codex')).toContainText('Entrou com a conta')
})

test('an installation goes on in the row with its window closed, and can be stopped', async ({ page }) => {
  await open(page)
  await row(page, 'Codex').getByRole('button', { name: 'Instalar' }).click()
  await page.keyboard.press('Escape')
  await expect(row(page, 'Codex')).toContainText(/Baixando|Conferindo/)
  await row(page, 'Codex').getByRole('button', { name: 'Parar' }).click()
  await expect(row(page, 'Codex')).toContainText('Não instalado no servidor')
})

test('a signed in account is left from its window', async ({ page }) => {
  const accounts = await open(page)
  await accounts.getByRole('button', { name: /^Claude Code/ }).first().click()
  const form = dialog(page, 'Conta')
  await expect(form).toContainText('Quem está respondendo agora termina com a conta em que começou.')
  await expect(form.getByRole('button', { name: 'Trocar de conta' })).toBeVisible()
  await form.getByRole('button', { name: 'Sair', exact: true }).click()
  await expect(form.getByRole('button', { name: 'Entrar', exact: true })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(accounts.getByRole('button', { name: 'Entrar: Claude Code' })).toBeVisible()
})

test('a newer version and a program that does not open are each put right with a touch', async ({ page }) => {
  await open(page, 'broken')
  await expect(row(page, '2.1.354')).toContainText('2.1.354. A 2.1.357 está pronta')
  await expect(row(page, 'Codex')).toContainText('Não abriu na última vez')
  await page.getByRole('button', { name: 'Atualizar: Claude Code' }).click()
  await expect(dialog(page, 'Instalando o Claude Code')).toHaveCount(0, { timeout: 15_000 })
  await expect(page.getByRole('button', { name: 'Atualizar: Claude Code' })).toHaveCount(0)
  await row(page, 'Codex').getByRole('button', { name: 'Consertar' }).click()
  await expect(dialog(page, 'Instalando o Codex')).toHaveCount(0, { timeout: 15_000 })
  await expect(row(page, 'Codex')).toContainText('Falta entrar')
})

photographed('the accounts that wait to be signed in or installed', 'accounts-list', async (page) => {
  await open(page)
  await expect(row(page, 'Codex')).toContainText('Não instalado no servidor')
})

photographed('signing in to Claude', 'accounts-claude', async (page) => {
  await open(page)
  await enterWork(page)
  await expect(dialog(page, 'Entrar no Claude').getByRole('textbox')).toBeVisible()
})

photographed('a code that no longer works', 'accounts-spent', async (page) => {
  await open(page)
  await enterWork(page)
  await dialog(page, 'Entrar no Claude').getByRole('textbox').fill('velho')
  await page.keyboard.press('Enter')
  await expect(dialog(page, 'Entrar no Claude')).toContainText('Este código não serve mais')
})

photographed('signing in to Codex', 'accounts-codex', async (page) => {
  await open(page, 'broken')
  await row(page, 'Codex').getByRole('button', { name: 'Consertar' }).click()
  await expect(dialog(page, 'Instalando o Codex')).toHaveCount(0, { timeout: 15_000 })
  await page.getByRole('button', { name: 'Entrar: Codex' }).click()
  await expect(dialog(page, 'Entrar no Codex')).toContainText('KD7F-4MQ2R')
})

photographed('an installation under way', 'accounts-installing', async (page) => {
  await open(page)
  await row(page, 'Codex').getByRole('button', { name: 'Instalar' }).click()
  await page.keyboard.press('Escape')
  await expect(row(page, 'Codex').getByRole('button', { name: 'Parar' })).toBeVisible()
})

photographed('a newer version and a program that does not open', 'accounts-programs', async (page) => {
  await open(page, 'broken')
  await expect(page.getByRole('button', { name: 'Atualizar: Claude Code' })).toBeVisible()
})

photographed('the window of an account that is signed in', 'accounts-signed-in', async (page) => {
  const accounts = await open(page)
  await accounts.getByRole('button', { name: /^Claude Code/ }).first().click()
  await expect(dialog(page, 'Conta')).toContainText('Sair')
})
