import { expect, test, type Page } from '@playwright/test'

const card = (page: Page, name: string) => page.getByRole('region', { name })
const dialog = (page: Page, name: string) => page.getByRole('dialog', { name })

async function openSettings(page: Page, path = '') {
  await page.goto(`/?scene=still#/configuracoes${path}`)
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
}

test('models show their account, and a key can be set and removed', async ({ page }) => {
  await openSettings(page)
  const models = card(page, 'Modelos e contas')
  await expect(models).toContainText('Login deste computador')
  await expect(models).toContainText('Chave de API com final 4f2a')

  await models.getByRole('button', { name: 'Adicionar conta' }).click()
  const form = dialog(page, 'Chave de API')
  await form.getByRole('radio', { name: 'Claude Code' }).check()
  const field = form.getByLabel('Chave do Claude Code')
  await expect(field).toHaveAttribute('type', 'password')
  await field.fill('sk-test-wxyz')
  await page.keyboard.press('Enter')
  await expect(form).toHaveCount(0)
  await expect(models).toContainText('Chave de API com final wxyz')

  await models.getByRole('button', { name: 'Adicionar conta' }).click()
  await form.getByRole('radio', { name: 'Claude Code' }).check()
  await expect(form.getByLabel('Chave do Claude Code')).toHaveValue('')
  await form.getByRole('button', { name: 'Remover chave' }).click()
  await dialog(page, 'Remover a chave?').getByRole('button', { name: 'Remover chave' }).click()
  await expect(models).toContainText('Instalado, sem login')
  await models.getByRole('button', { name: 'Conectar Claude Code' }).click()
  await expect(models).toContainText('Login deste computador')
})

test('the limit of everyone can be changed and taken away', async ({ page }) => {
  await openSettings(page)
  const limit = card(page, 'Limite de todos')
  await limit.getByRole('button', { name: 'Mudar limite' }).click()
  const field = page.getByRole('spinbutton', { name: 'Limite do mês, em US$' })
  await expect(field).toBeFocused()
  await field.fill('80')
  await page.keyboard.press('Enter')
  await expect(limit).toContainText(/de US\$\s80/)
  await limit.getByRole('button', { name: 'Mudar limite' }).click()
  await field.fill('')
  await page.keyboard.press('Enter')
  await expect(limit).toContainText('Sem limite')
})

test('connectors are added, switched, told when wrong and removed', async ({ page }) => {
  await openSettings(page)
  const connectors = card(page, 'Conectores')
  await expect(connectors).toContainText('14 ferramentas')
  await expect(connectors).toContainText('Recusou o acesso')
  await connectors.getByRole('switch', { name: 'Ligar GitHub' }).uncheck()
  await expect(connectors.getByRole('switch', { name: 'Ligar GitHub' })).not.toBeChecked()

  await connectors.getByRole('button', { name: 'Novo conector' }).click()
  const form = dialog(page, 'Novo conector')
  await form.getByRole('textbox', { name: 'Nome' }).fill('Docs')
  await form.getByRole('textbox', { name: 'Endereço' }).fill('http://localhost:9')
  await form.getByRole('button', { name: 'Salvar' }).click()
  await expect(form.getByRole('alert')).toHaveText('O endereço não respondeu.')
  await form.getByRole('textbox', { name: 'Endereço' }).fill('http://localhost:4100')
  await form.getByRole('button', { name: 'Salvar' }).click()
  await expect(form).toHaveCount(0)

  await connectors.getByRole('button', { name: /^Docs/ }).click()
  await dialog(page, 'Conector').getByRole('button', { name: 'Remover conector' }).click()
  await dialog(page, 'Remover Docs?').getByRole('button', { name: 'Remover conector' }).click()
  await expect(connectors).not.toContainText('Docs')
})

test('a key in the vault is kept, given to agents and deleted, and never shown', async ({ page }) => {
  await openSettings(page)
  const vault = card(page, 'Cofre')
  await vault.getByRole('button', { name: 'Guardar chave' }).click()
  const form = dialog(page, 'Guardar chave')
  await form.getByRole('textbox', { name: 'Nome' }).fill('Token de teste')
  await form.getByLabel('Valor').fill('segredo-1234')
  await form.getByRole('checkbox', { name: 'Ivo' }).check()
  await form.getByRole('button', { name: 'Salvar' }).click()
  await expect(vault).toContainText('Em uso por Ivo')
  await expect(vault).toContainText('•••• 1234')
  await expect(page.getByText('segredo-1234')).toHaveCount(0)

  await vault.getByRole('button', { name: /^Token de teste/ }).click()
  await expect(dialog(page, 'Chave guardada').getByLabel('Novo valor')).toHaveValue('')
  await dialog(page, 'Chave guardada').getByRole('button', { name: 'Apagar chave' }).click()
  await dialog(page, 'Apagar Token de teste?').getByRole('button', { name: 'Apagar chave' }).click()
  await expect(vault).not.toContainText('Token de teste')
})

test('a backup can be made now, and how to restore it is explained', async ({ page }) => {
  await openSettings(page)
  const backup = card(page, 'Backup')
  await expect(backup).toContainText('14 dias seguidos com cópia')
  await backup.getByRole('button', { name: 'Fazer agora' }).click()
  await backup.getByRole('button', { name: 'Restaurar' }).click()
  await expect(backup).toContainText('anarchy-bot restore')
  await expect(backup).toContainText('~/.local/share/anarchy/backups')
})

test('another browser can be ended and the code changed, both after asking', async ({ page }) => {
  await openSettings(page)
  const access = card(page, 'Acesso')
  await expect(access).toContainText('Você')
  await access.getByRole('button', { name: 'Encerrar' }).click()
  await dialog(page, 'Encerrar Celular?').getByRole('button', { name: 'Encerrar' }).click()
  await expect(access).not.toContainText('Celular')
  await access.getByRole('button', { name: 'Trocar o código' }).click()
  await dialog(page, 'Trocar o código?').getByRole('button', { name: 'Trocar o código' }).click()
  await expect(access).toContainText('482913')
})

test('theme and language are kept by the browser, the theme already at the first paint', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' })
  await openSettings(page)
  await page.getByRole('radio', { name: 'Escuro' }).check()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  // Set before the app runs: the script of the page alone is enough.
  await page.route('**/assets/*.js', (route) => route.abort())
  await page.reload()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await page.unroute('**/assets/*.js')
  await page.reload()

  await page.getByRole('combobox', { name: 'Idioma' }).selectOption('en')
  await expect(page.getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible()
  await page.getByRole('radio', { name: 'System' }).check()
  await expect(page.locator('html')).not.toHaveAttribute('data-theme')
})

test('the notices of a conversation lead to the right place', async ({ page }) => {
  await page.goto('/?scene=states')
  await page.getByRole('button', { name: 'Conectar' }).click()
  await expect(card(page, 'Modelos e contas')).toBeFocused()
  await page.goBack()
  await page.getByRole('button', { name: 'Aumentar' }).click()
  await expect(page.getByRole('textbox', { name: 'Nome' })).toHaveValue('Nina')
})

test('on the phone, a list of groups and one screen for each', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await openSettings(page)
  await expect(page.getByRole('link', { name: /Modelos e contas.*Claude Code e Codex conectados/s })).toBeVisible()
  await page.getByRole('link', { name: /Cofre.*2 chaves guardadas/s }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Cofre' })).toBeVisible()
  await expect(page.getByRole('button', { name: /Chave do Pix de teste/ })).toBeVisible()
  await page.getByRole('link', { name: 'Voltar' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Configurações' })).toBeVisible()
})
