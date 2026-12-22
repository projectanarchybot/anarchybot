import { expect, test, type Page } from '@playwright/test'

const heading = (page: Page, name: string) => page.getByRole('heading', { name })
const step = (page: Page, name: string) => page.getByRole('region', { name })
const create = (page: Page) => page.getByRole('button', { name: 'Criar e conversar' })

test('three choices lead straight to the first conversation', async ({ page }) => {
  await page.goto('/?scene=first')
  await expect(heading(page, 'Três escolhas e você já conversa')).toBeVisible()
  await expect(create(page)).toBeDisabled()

  const model = step(page, 'Conecte um modelo')
  await expect(model).toContainText('Instalado, sem login')
  await expect(model).toContainText('npm install -g @openai/codex')
  await model.getByRole('button', { name: 'Conectar Claude Code' }).press('Enter')
  await expect(model).toContainText('Conectado')

  await step(page, 'Escolha a pasta').getByRole('button', { name: 'Abrir outra pasta' }).click()
  const path = page.getByRole('combobox', { name: 'Caminho da pasta' })
  await path.fill('~/projetos/painel-vendas')
  await page.getByRole('button', { name: 'Abrir pasta' }).click()
  await expect(step(page, 'Escolha a pasta').getByRole('button', { name: /painel-vendas/ })).toHaveAttribute('aria-pressed', 'true')

  await create(page).click()
  await expect(page.getByRole('alert')).toHaveText('Dê um nome.')
  await page.getByRole('radio', { name: 'Folha, Verde' }).check()
  await page.getByRole('textbox', { name: 'Nome' }).fill('Bia')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { level: 1, name: 'O que vamos fazer em painel-vendas?' })).toBeVisible()
  await expect(page.getByRole('textbox', { name: 'O que você precisa' })).toBeFocused()
  await expect(page.getByRole('checkbox', { name: /Bia/ })).toBeChecked()
})

test('an API key connects a model too', async ({ page }) => {
  await page.goto('/?scene=first')
  await page.getByRole('button', { name: 'Usar uma chave de API' }).click()
  const form = page.getByRole('dialog', { name: 'Chave de API' })
  await form.getByLabel('Chave do Claude Code').fill('sk-test-abcd')
  await page.keyboard.press('Enter')
  await expect(step(page, 'Conecte um modelo')).toContainText('Chave de API com final abcd')
})

test('on the phone, finished steps close to one line', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=first')
  await page.getByRole('button', { name: 'Conectar Claude Code' }).click()
  await expect(page.getByText('Modelo conectado')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Usar uma chave de API' })).toBeHidden()
  await expect(step(page, 'Escolha a pasta')).toBeVisible()
  await page.getByText('Modelo conectado').click()
  await expect(page.getByRole('button', { name: 'Usar uma chave de API' })).toBeVisible()
})

test('where only API keys are taken, no login is offered', async ({ page }) => {
  await page.goto('/?scene=keys')
  const model = step(page, 'Conecte um modelo')
  await expect(model).toContainText('Falta a chave de API')
  await expect(model.getByRole('button', { name: 'Conectar Claude Code' })).toHaveCount(0)

  await page.goto('/?scene=keys#/configuracoes/modelos')
  const accounts = page.getByRole('region', { name: 'Contas' })
  await expect(accounts).toContainText('Falta a chave de API')
  await expect(accounts.getByRole('button', { name: 'Conectar Claude Code' })).toHaveCount(0)
  await accounts.getByRole('button', { name: /^Claude Code/ }).click()
  const form = page.getByRole('dialog', { name: 'Conta' })
  await expect(form).not.toContainText('rode este comando')
  await form.getByLabel('Chave de API', { exact: true }).fill('sk-test-wxyz')
  await page.keyboard.press('Enter')
  await expect(accounts).toContainText('Chave de API com final wxyz')
})
