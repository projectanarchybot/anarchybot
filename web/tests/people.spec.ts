import { expect, test, type Page } from '@playwright/test'
import { card, dialog } from './regions'

async function openPeople(page: Page) {
  await page.goto('/?scene=house#/configuracoes/pessoas')
  await expect(page.getByRole('heading', { name: 'Quem tem acesso' })).toBeVisible()
}

test('what is divided with the house is turned on and off', async ({ page }) => {
  await openPeople(page)
  const sharing = card(page, 'O que vocês compartilham')
  const spending = sharing.getByRole('switch', { name: /^Seus gastos/ })
  await expect(sharing.getByRole('switch', { name: /^Lista de compras/ })).toBeChecked()
  await expect(spending).not.toBeChecked()
  await expect(sharing).toContainText('Só você vê')
  await spending.check()
  await expect(spending).toBeChecked()
  await expect(sharing).toContainText('Todos veem')
})

test('what each role may do tells the administrator apart', async ({ page }) => {
  await openPeople(page)
  const roles = page.getByRole('table', { name: 'O que cada papel pode' })
  await expect(roles.getByRole('columnheader')).toHaveCount(4)
  await expect(roles.getByRole('columnheader').nth(2)).toHaveText('Admin.')
  await expect(roles.getByRole('row', { name: /Convidar/ }).getByRole('cell')).toContainText(['Não', 'Não', 'Sim', 'Sim'])
})

test('a link for several is made and turned off', async ({ page }) => {
  await openPeople(page)
  const invite = card(page, 'Convidar alguém')
  await invite.getByRole('radio', { name: 'Várias' }).check()
  await invite.getByLabel('Até quantas').fill('3')
  await expect(invite.getByRole('combobox', { name: 'Entram como' })).toHaveValue('viewer')
  await invite.getByRole('button', { name: 'Criar link' }).click()
  await expect(invite.locator('code')).toContainText('#invite=')
  await expect(page.getByText(/0 de 3 entraram/)).toBeVisible()
  await invite.getByRole('button', { name: 'Desativar o link' }).click()
  await expect(page.getByText(/0 de 3 entraram/)).toHaveCount(0)
  await expect(invite.getByRole('button', { name: 'Criar link' })).toBeVisible()
})

test('a role with a name is made, given and removed', async ({ page }) => {
  await openPeople(page)
  const roles = card(page, 'Papéis')
  await expect(roles).toContainText('Conversam com 2 bots, sem gastar')

  await roles.getByRole('button', { name: 'Criar papel' }).click()
  const made = dialog(page, 'Novo papel')
  await made.getByRole('textbox', { name: 'Nome' }).fill('Visitas')
  await made.getByRole('radio', { name: 'Só vê' }).check()
  await made.getByRole('button', { name: 'Salvar' }).click()
  await expect(roles.getByRole('button', { name: /^Visitas/ })).toContainText('Só veem')

  await page.getByRole('combobox', { name: 'Papel de Caio' }).selectOption({ label: 'Visitas' })
  await roles.getByRole('button', { name: /^Visitas/ }).click()
  const form = dialog(page, 'Visitas')
  // Someone has it, so it stays.
  await expect(form).toContainText('Alguém ainda tem este papel.')
  await expect(form.getByRole('button', { name: 'Apagar papel' })).toHaveCount(0)
  await page.keyboard.press('Escape')

  await page.getByRole('combobox', { name: 'Papel de Caio' }).selectOption('member')
  await roles.getByRole('button', { name: /^Visitas/ }).click()
  await form.getByRole('button', { name: 'Apagar papel' }).click()
  await expect(roles).not.toContainText('Visitas')
})

test('who uses a bot is chosen on its page', async ({ page }) => {
  await page.goto('/?scene=house#/agentes/dora')
  const uses = card(page, 'Quem usa Dora')
  await expect(uses.getByRole('radio', { name: 'Escolhidos' })).toBeChecked()
  await expect(uses).toContainText('Usa e muda')
  await uses.getByRole('combobox', { name: 'O que Théo faz com este bot' }).selectOption('none')
  await expect(uses.getByRole('listitem').filter({ hasText: 'Théo' })).toContainText('Não usa')
  await uses.getByRole('radio', { name: 'Só eu' }).check()
  await expect(uses.getByRole('listitem')).toHaveCount(0)
})

test('a link for an address is sent by the account of e-mail there is', async ({ page }) => {
  await page.goto('/?scene=life#/configuracoes/pessoas')
  const invite = card(page, 'Convidar alguém')
  await invite.getByRole('textbox', { name: 'Nome ou e-mail' }).fill('rita@exemplo.com')
  await invite.getByRole('button', { name: 'Criar convite' }).click()
  await invite.getByRole('button', { name: 'Enviar por e-mail' }).click()
  await expect(invite).toContainText('Enviado para rita@exemplo.com.')
})
