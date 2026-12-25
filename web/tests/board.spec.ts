import { expect, test, type Page } from '@playwright/test'

const column = (page: Page, name: string) => page.getByRole('region', { name, exact: true })
const card = (page: Page, title: string) => page.getByRole('article').filter({ has: page.getByRole('button', { name: title, exact: true }) })
const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()

async function open(page: Page) {
  await page.goto('/?scene=board#/conversas')
  await page.getByRole('link', { name: 'Quadro' }).click()
  await expect(column(page, 'Espera você').getByRole('article')).toHaveCount(2)
}

/** Opens what can be done with a card, and does it. */
async function on(page: Page, title: string, action: string) {
  await press(page, title)
  await press(page, action)
}

test('a task is written, given to a bot, finished and removed', async ({ page }) => {
  await open(page)
  await page.getByRole('link', { name: 'Nova tarefa' }).first().click()
  const form = page.getByRole('dialog', { name: 'Nova tarefa' })
  await form.getByRole('textbox', { name: 'Nome' }).fill('Ligar para a vó')
  await form.getByRole('button', { name: 'Salvar' }).click()
  await expect(column(page, 'A fazer').getByRole('article').filter({ hasText: 'Ligar para a vó' })).toBeVisible()

  await on(page, 'Ligar para a vó', 'Começar')
  const picking = page.getByRole('dialog', { name: 'Qual bot faz?' })
  await picking.getByRole('button', { name: 'Começar' }).click()
  await expect(column(page, 'Fazendo').getByRole('article').filter({ hasText: 'Ligar para a vó' })).toBeVisible()

  await on(page, 'Ligar para a vó', 'Parar o bot e marcar como pronta')
  // It is the last of the column, and only the cards near what is seen are drawn.
  const done = column(page, 'Pronto')
  await expect(async () => {
    await done.getByRole('listitem').last().scrollIntoViewIfNeeded()
    await expect(done.getByRole('article').filter({ hasText: 'Ligar para a vó' })).toBeVisible({ timeout: 500 })
  }).toPass()

  await on(page, 'Ligar para a vó', 'Apagar')
  await page.getByRole('dialog').getByRole('button', { name: 'Apagar Ligar para a vó' }).click()
  await expect(card(page, 'Ligar para a vó')).toHaveCount(0)
})

test('the keyboard moves a card between columns and in its column', async ({ page }) => {
  await open(page)
  const titles = column(page, 'A fazer').getByRole('heading', { level: 3 })
  await page.getByRole('button', { name: 'Trocar a senha do banco', exact: true }).press('Alt+ArrowDown')
  await expect(titles.nth(1)).toContainText('Trocar a senha do banco')
  await page.getByRole('button', { name: 'Trocar a senha do banco', exact: true }).press('Alt+ArrowRight')
  await page.getByRole('dialog', { name: 'Qual bot faz?' }).getByRole('button', { name: 'Começar' }).click()
  await expect(column(page, 'Fazendo').getByRole('article').filter({ hasText: 'Trocar a senha' })).toBeVisible()
})

test('a card dragged away from its bot goes back to be done', async ({ page }) => {
  await open(page)
  const doing = column(page, 'Fazendo').getByRole('article').filter({ hasText: 'Conferir preços de Recife' })
  await doing.dragTo(column(page, 'A fazer'))
  await expect(column(page, 'A fazer').getByRole('article').filter({ hasText: 'Conferir preços de Recife' })).toBeVisible()
})

test('a card that waits is answered where it is', async ({ page }) => {
  await open(page)
  await card(page, 'Responder a escola').getByRole('button', { name: 'Ver', exact: true }).click()
  await expect(card(page, 'Responder a escola')).toContainText('Confirmo a presença do Théo')
  await expect(card(page, 'Responder a escola').getByRole('button', { name: /Permitir|Enviar/ })).toBeVisible()
})

test('only the cards of the bot chosen are shown', async ({ page }) => {
  await open(page)
  await page.getByRole('group', { name: 'Mostrar de quem' }).getByRole('button', { name: 'Dora' }).click()
  await expect(column(page, 'Fazendo').getByRole('article')).toHaveCount(1)
  await press(page, 'Todos')
  await expect(column(page, 'Fazendo').getByRole('article')).toHaveCount(2)
})

test('a phone shows one column at a time, with the four counted', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=board#/conversas')
  await page.getByRole('navigation', { name: 'Seções' }).getByRole('link', { name: 'Quadro' }).click()
  await expect(page.getByRole('button', { name: /2\s*Espera/ })).toHaveAttribute('aria-pressed', 'true')
  await expect(page.getByRole('article')).toHaveCount(2)
  await page.getByRole('button', { name: /2\s*Fazendo/ }).click()
  await expect(card(page, 'Lista de compras')).toBeVisible()
})

test('of five hundred cards only those in sight are drawn', async ({ page }) => {
  await page.goto('/?scene=crowd#/quadro')
  const list = column(page, 'A fazer').getByRole('list')
  await expect(card(page, 'Tarefa 1')).toBeVisible()
  expect(await list.getByRole('article').count()).toBeLessThan(40)
  await list.hover()
  await expect(async () => {
    await page.mouse.wheel(0, 100_000)
    await expect(card(page, 'Tarefa 500')).toBeVisible({ timeout: 500 })
  }).toPass()
  expect(await list.getByRole('article').count()).toBeLessThan(40)
})
