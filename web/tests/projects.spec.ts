import { expect, test, type Page } from '@playwright/test'

const card = (page: Page) => page.getByRole('button', { name: /^Projeto/ })
const path = (page: Page) => page.getByRole('combobox', { name: 'Caminho da pasta' })
const title = (page: Page, name: string | RegExp) => page.getByRole('heading', { level: 1, name })

async function openFolderDialog(page: Page) {
  await page.goto('/?scene=still#/conversas')
  await card(page).click()
  await page.getByRole('button', { name: /Abrir outra pasta/ }).click()
  await expect(path(page)).toBeFocused()
}

test('changes project from the menu under the card', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  await card(page).press('Enter')
  const other = page.getByRole('button', { name: /^loja-da-ana/ })
  await expect(other).toContainText('~/projetos, 1 conversa')
  await page.keyboard.press('Escape')
  await expect(other).toBeHidden()
  await expect(card(page)).toBeFocused()

  await card(page).click()
  await other.click()
  await expect(other).toBeHidden()
  await expect(card(page)).toContainText('loja-da-ana')
  await expect(title(page, 'Vitrine nova')).toBeVisible()
})

test('opens another folder, completing its path with the keyboard', async ({ page }) => {
  await openFolderDialog(page)
  await expect(path(page)).toHaveValue('~/projetos/')
  await expect(page.getByRole('option')).toHaveText([/agenda-facil.*Já aberto/s, /loja-da-ana.*Já aberto/s, /painel-vendas/, /robo-de-precos/])
  await page.keyboard.press('ArrowUp')
  await expect(page.getByRole('option', { selected: true })).toContainText('robo-de-precos')
  await path(page).pressSequentially('pai')
  await expect(page.getByRole('option', { selected: true })).toContainText('painel-vendas')
  await page.keyboard.press('Enter')
  await expect(path(page)).toHaveValue('~/projetos/painel-vendas/')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(title(page, 'O que vamos fazer em painel-vendas?')).toBeVisible()
  await expect(card(page)).toContainText('painel-vendas')
})

test('says when a folder cannot be opened, and stays', async ({ page }) => {
  await openFolderDialog(page)
  await path(page).fill('~/loja-antiga')
  await page.getByRole('button', { name: 'Abrir pasta' }).click()
  await expect(page.getByRole('dialog').getByRole('status')).toContainText('o programa não pode abri-la')
  await expect(path(page)).toHaveAttribute('aria-invalid', 'true')
  await expect(path(page)).toBeFocused()
  await path(page).press('End')
  await path(page).press('Backspace')
  await expect(path(page)).toHaveAttribute('aria-invalid', 'false')
})

test('a new conversation can be started in another project', async ({ page }) => {
  await page.goto('/?scene=still#/nova')
  const dialog = page.getByRole('dialog', { name: 'Nova conversa' })
  await dialog.getByRole('combobox', { name: 'Pasta' }).selectOption({ label: 'site-pessoal' })
  // Nothing changes until the conversation begins.
  await expect(card(page)).toContainText('agenda-facil')
  await dialog.getByRole('textbox', { name: 'O que você precisa' }).fill('Atualiza o site')
  await page.keyboard.press('Enter')
  await expect(title(page, 'Atualiza o site')).toBeVisible()
  await expect(card(page)).toContainText('site-pessoal')
})

test('on the phone, changes project from the name on top', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=still#/conversas')
  await page.getByRole('button', { name: 'agenda-facil' }).click()
  await page.getByRole('button', { name: /loja-da-ana/ }).click()
  await expect(page.getByRole('link', { name: /^Dora/ })).toContainText('Dora terminou ontem')
})
