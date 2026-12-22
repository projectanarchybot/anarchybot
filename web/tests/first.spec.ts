import { expect, test, type Page } from '@playwright/test'

const heading = (page: Page, name: string) => page.getByRole('heading', { name })
const press = (page: Page, name: string) => page.getByRole('button', { name }).click()

/** Past the two first steps, with nobody else chosen, to where the account is asked for. */
async function account(page: Page, scene: string) {
  await page.goto(`/?scene=${scene}`)
  await press(page, 'Continuar')
  await press(page, 'Escolher depois')
  await expect(heading(page, 'Conecte a conta da IA')).toBeVisible()
}

test('three steps end on the first screen, with the bots chosen and a first request suggested', async ({ page }) => {
  await page.goto('/?scene=first')
  await expect(heading(page, 'Quem vai estar com você?')).toBeVisible()
  await page.getByRole('textbox', { name: 'Nome' }).fill('Bia Maria')
  await press(page, 'Continuar')
  await expect(page.getByRole('alert')).toHaveText('Use só letras, números, - e _, sem espaços.')
  await page.getByRole('textbox', { name: 'Nome' }).fill('Bia')
  await page.getByRole('radio', { name: 'Folha' }).check()
  await page.getByRole('textbox', { name: 'Como devo chamar você?' }).fill('Marina')
  await press(page, 'Continuar')

  await expect(heading(page, 'Quem vai ajudar você?')).toBeVisible()
  await page.getByRole('checkbox', { name: 'Nina' }).check()
  await page.getByRole('checkbox', { name: 'Tobias' }).check()
  await press(page, 'Continuar com 3 bots')

  const start = page.getByRole('button', { name: 'Começar' })
  await expect(start).toBeDisabled()
  await page.getByRole('button', { name: 'Conectar Claude Code' }).press('Enter')
  await start.click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(/^(Bom dia|Boa tarde|Boa noite), Marina/)
  await expect(page.getByRole('textbox', { name: 'Peça, anote ou pergunte' })).toHaveValue('Me lembre dos compromissos desta semana')
  for (const name of ['Bia', 'Nina', 'Tobias']) {
    await expect(page.getByRole('navigation', { name: 'Conversas' }).getByRole('link', { name: new RegExp(name) })).toBeVisible()
  }
})

test('an API key connects the account too', async ({ page }) => {
  await account(page, 'first')
  await press(page, 'Usar uma chave de API')
  const form = page.getByRole('dialog', { name: 'Chave de API' })
  await form.getByLabel('Chave do Claude Code').fill('sk-test-abcd')
  await page.keyboard.press('Enter')
  await expect(page.getByText('Chave de API com final abcd')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Começar' })).toBeEnabled()
})

test('where only API keys are taken, no login is offered', async ({ page }) => {
  await account(page, 'keys')
  await expect(page.getByRole('main')).toContainText('Falta a chave de API')
  await expect(page.getByRole('button', { name: 'Conectar Claude Code' })).toHaveCount(0)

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
