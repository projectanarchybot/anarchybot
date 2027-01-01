import { expect, test, type Page } from '@playwright/test'

const card = (page: Page, name: string) => page.getByRole('article', { name })
const push = (page: Page) => page.getByRole('article').filter({ hasText: 'git push origin corrige-pix' })
const greeting = (page: Page) => page.getByRole('heading', { level: 1 })
const waiting = (page: Page, text: string) => expect(page.getByRole('status').filter({ hasText: text })).toBeAttached()

test('each request on the first screen says who, where, why and how long it has', async ({ page }) => {
  await page.goto('/?scene=still')
  await waiting(page, 'Dois esperam você')
  await expect(push(page)).toContainText('Nina em Pix cobrado em dobro')
  await expect(push(page)).toContainText('Vence em 12 min')
  await expect(push(page)).toContainText('Quero enviar o ramo corrige-pix')
})

test('answering with the keyboard moves the focus to the next request, and the last one leaves it on the greeting', async ({ page }) => {
  await page.goto('/?scene=still')
  await push(page).getByRole('button', { name: 'Autorizar', exact: true }).press('Enter')
  await waiting(page, 'Um espera você')
  const left = card(page, 'Executar um comando')
  await expect(left.getByRole('button', { name: 'Não autorizar' })).toBeFocused()
  await left.getByRole('button', { name: 'Não autorizar' }).press('Enter')
  await expect(page.getByRole('article')).toHaveCount(0)
  await expect(greeting(page)).toBeFocused()
  await expect(page.getByRole('link', { name: 'Início', exact: true })).toBeVisible()
})

test('a request can be allowed for the whole conversation, and its conversation opened', async ({ page }) => {
  await page.goto('/?scene=still')
  await push(page).getByRole('button', { name: 'Mudar' }).click()
  await expect(greeting(page)).toHaveText('Pix cobrado em dobro')
  await expect(page.getByRole('textbox', { name: 'Peça, anote ou pergunte' })).toBeFocused()
  await page.goBack()
  await push(page).getByRole('button', { name: 'Sempre nesta conversa' }).click()
  await expect(push(page)).toHaveCount(0)
})

test('what is asked every time offers no "always"', async ({ page }) => {
  await page.goto('/?scene=still&each')
  await expect(push(page).getByRole('button', { name: 'Somente nesta solicitação' })).toBeVisible()
  await expect(push(page).getByRole('button', { name: 'Sempre nesta conversa' })).toHaveCount(0)
})

test('a conversation keeps what was answered in it', async ({ page }) => {
  await page.goto('/?scene=still#/conversa/agenda')
  const happened = page.getByRole('region', { name: 'O que aconteceu' })
  await expect(happened).toContainText('Autorizado: cargo test')
  await expect(happened).toContainText('Recusado: rm -r telas-antigas')
})

test('on the phone, the first tab counts them', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=still#/conversas')
  await page.getByRole('link', { name: /^Início/ }).click()
  await expect(page.getByRole('article')).toHaveCount(2)
  await expect(push(page)).toContainText('Nina, vence em 12 min')
})
