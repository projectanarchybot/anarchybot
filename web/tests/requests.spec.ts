import { expect, test, type Page } from '@playwright/test'

const card = (page: Page, name: string) => page.getByRole('article', { name })
const push = (page: Page) => page.getByRole('article').filter({ hasText: 'git push origin corrige-pix' })
const title = (page: Page, name: string) => page.getByRole('heading', { level: 1, name })
const answeredList = (page: Page) => page.locator('section', { has: page.getByRole('heading', { name: 'Já respondidos' }) })

async function openRequests(page: Page) {
  await page.goto('/?scene=still#/conversas')
  await page.getByRole('link', { name: /^Pedidos 2/ }).click()
  await expect(title(page, 'Dois pedidos esperam você')).toBeVisible()
}

test('each request says who, where, why and how long it has', async ({ page }) => {
  await openRequests(page)
  await expect(push(page)).toContainText('Nina em Pix cobrado em dobro')
  await expect(push(page)).toContainText('Vence em 12 min')
  await expect(push(page)).toContainText('Quero enviar o ramo corrige-pix')
  await expect(answeredList(page).getByRole('listitem')).toHaveText([/cargo test.*Autorizado/s, /telas-antigas.*Recusado/s, /Sem resposta.*Venceu/s])
})

test('answering with the keyboard moves the focus to the next request, and the last one leaves it on the title', async ({ page }) => {
  await openRequests(page)
  await push(page).getByRole('button', { name: 'Autorizar' }).press('Enter')
  await expect(title(page, 'Um pedido espera você')).toBeVisible()
  const left = card(page, 'Rodar um comando')
  await expect(left.getByRole('button', { name: 'Autorizar' })).toBeFocused()
  await expect(answeredList(page).getByRole('listitem').first()).toContainText('git push origin corrige-pix')
  await left.getByRole('button', { name: 'Recusar' }).press('Enter')
  await expect(title(page, 'Nenhum pedido esperando')).toBeFocused()
  await expect(page.getByText('o pedido aparece aqui')).toBeVisible()
  await expect(page.getByRole('link', { name: 'Pedidos', exact: true })).toBeVisible()
})

test('a request can be allowed for the whole conversation, and its conversation opened', async ({ page }) => {
  await openRequests(page)
  await push(page).getByRole('button', { name: 'Abrir conversa' }).click()
  await expect(title(page, 'Pix cobrado em dobro')).toBeVisible()
  await page.goBack()
  await push(page).getByRole('button', { name: 'Sempre nesta conversa' }).click()
  await expect(push(page)).toHaveCount(0)
})

test('only the requests of this folder can be shown', async ({ page }) => {
  await openRequests(page)
  await page.getByRole('button', { name: /^Projeto/ }).click()
  await page.getByRole('button', { name: /site-pessoal/ }).click()
  await expect(page.getByRole('article')).toHaveCount(2)
  await page.getByRole('radio', { name: 'Só esta pasta' }).check()
  await expect(title(page, 'Nenhum pedido esperando')).toBeVisible()
})

test('on the phone, the tab counts them', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=still#/conversas')
  await page.getByRole('link', { name: /Pedidos/ }).click()
  await expect(page.getByRole('article')).toHaveCount(2)
  await expect(push(page)).toContainText('Nina, vence em 12 min')
})
