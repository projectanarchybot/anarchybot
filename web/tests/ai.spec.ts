import { expect, test, type Page } from '@playwright/test'
import { photographed } from './photos'
import { card, dialog } from './regions'

async function open(page: Page) {
  await page.goto('/?scene=signin#/configuracoes/modelos')
  await expect(row(page, 'OpenRouter')).toBeVisible()
}

const row = (page: Page, name: string) => card(page, 'Contas').getByRole('list').first().getByRole('listitem').filter({ hasText: name })
const enter = (page: Page, name: string) => page.getByRole('button', { name: `Entrar: ${name}` }).click()

async function paste(page: Page, name: string, key: string) {
  await dialog(page, name).getByLabel('Chave', { exact: true }).fill(key)
  await dialog(page, name).getByRole('button', { name: 'Conectar' }).click()
}

async function linkOpenRouter(page: Page) {
  await open(page)
  await enter(page, 'OpenRouter')
  await dialog(page, 'OpenRouter').getByRole('button', { name: 'Usar uma chave' }).click()
  await paste(page, 'OpenRouter', 'sk-or-exemplo-1234')
  await expect(dialog(page, 'OpenRouter')).toHaveCount(0)
  await expect(row(page, 'OpenRouter')).toContainText(/Saldo: US\$\s7,50/)
}

async function allModels(page: Page) {
  await linkOpenRouter(page)
  await row(page, 'OpenRouter').getByRole('button', { name: /OpenRouter/ }).click()
  await dialog(page, 'OpenRouter').getByRole('button', { name: 'Ver todas as IAs' }).click()
  const models = dialog(page, 'IAs do OpenRouter')
  await expect(models.getByRole('listitem').first()).toBeVisible()
  return models
}

test('OpenRouter gives a page where the person says yes, with nothing to type', async ({ page }) => {
  await open(page)
  await enter(page, 'OpenRouter')
  const linking = dialog(page, 'OpenRouter')
  await expect(linking.getByRole('link', { name: 'Abrir openrouter.ai' })).toHaveAttribute('href', /^https:\/\/openrouter\.ai\/auth/)
  await expect(linking.getByRole('textbox')).toHaveCount(0)
  await expect(linking.getByLabel('Chave', { exact: true })).toHaveCount(0)
})

test('DeepSeek takes one key, beside the page where it is made, and says when it is refused', async ({ page }) => {
  await open(page)
  await enter(page, 'DeepSeek')
  const linking = dialog(page, 'DeepSeek')
  await expect(linking.getByRole('link', { name: 'Criar chave' })).toHaveAttribute('href', 'https://platform.deepseek.com/api_keys')
  await paste(page, 'DeepSeek', 'errada')
  await expect(linking).toContainText('O serviço recusou a chave')
  await expect(linking.getByLabel('Chave', { exact: true })).toHaveValue('errada')
  await paste(page, 'DeepSeek', 'sk-exemplo-5678')
  await expect(linking).toHaveCount(0)
  await expect(row(page, 'DeepSeek')).toContainText('Conectado')
})

test('MiniMax takes the key alone, with no region asked, and shows no balance', async ({ page }) => {
  await open(page)
  await enter(page, 'MiniMax')
  const linking = dialog(page, 'MiniMax')
  // The key is the one field: no region is picked nor typed.
  await expect(linking.getByRole('textbox')).toHaveCount(1)
  await expect(linking.getByLabel('Chave', { exact: true })).toBeVisible()
  await expect(linking.getByRole('combobox')).toHaveCount(0)
  await expect(linking.getByRole('radio')).toHaveCount(0)
  await paste(page, 'MiniMax', 'sk-exemplo-9012')
  await expect(linking).toHaveCount(0)
  await expect(row(page, 'MiniMax')).toContainText('9012')
  await expect(row(page, 'MiniMax')).not.toContainText('Saldo')
})

// Hundreds of rows drawn at once would stall a phone.
test('the whole list is searched, drawn a window at a time, and chosen from', async ({ page }) => {
  const models = await allModels(page)
  expect(await models.getByRole('listitem').count()).toBeLessThan(60)
  await models.getByRole('searchbox', { name: 'Buscar IA' }).fill('modelo 12')
  const chosen = models.getByRole('switch', { name: 'Usar Exemplo: modelo 12', exact: true })
  await chosen.check()
  await expect(chosen).toBeChecked()
})

test('OpenCode is entered by a code on its page', async ({ page }) => {
  await open(page)
  await enter(page, 'OpenCode')
  await expect(dialog(page, 'Entrar no OpenCode')).toContainText('WXYZ-9K2Q')
})

async function antigravity(page: Page) {
  await open(page)
  await enter(page, 'Antigravity')
  const entering = dialog(page, 'Entrar no Antigravity')
  await expect(entering.getByRole('link', { name: 'Abrir google.com' })).toBeVisible({ timeout: 20_000 })
  return entering
}

test('Antigravity is installed by the same touch, and then takes the code of Google', async ({ page }) => {
  const entering = await antigravity(page)
  await entering.getByRole('textbox', { name: 'Cole aqui o código que o site mostrar' }).fill('abc123')
  await entering.getByRole('button', { name: 'Entrar', exact: true }).click()
  await expect(entering).toHaveCount(0)
})

photographed('the other AIs among the accounts', 'f800', open)
photographed('the yes of OpenRouter', 'f800-entrar', async (page) => {
  await open(page)
  await enter(page, 'OpenRouter')
  await expect(dialog(page, 'OpenRouter').getByRole('link')).toBeVisible()
})
photographed('the models of OpenRouter', 'f800-modelos', async (page) => void (await allModels(page)))
photographed('the key of DeepSeek', 'f801', async (page) => {
  await open(page)
  await enter(page, 'DeepSeek')
  await expect(dialog(page, 'DeepSeek')).toBeVisible()
})
photographed('the key of MiniMax', 'f806', async (page) => {
  await open(page)
  await enter(page, 'MiniMax')
  await expect(dialog(page, 'MiniMax')).toBeVisible()
})
photographed('the sign-in of OpenCode', 'f802', async (page) => {
  await open(page)
  await enter(page, 'OpenCode')
  await expect(dialog(page, 'Entrar no OpenCode')).toContainText('WXYZ-9K2Q')
})
photographed('the sign-in of Antigravity', 'f803', async (page) => void (await antigravity(page)))
