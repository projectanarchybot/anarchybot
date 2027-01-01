import { expect, test, type Page } from '@playwright/test'

const bar = (page: Page) => page.getByRole('navigation', { name: 'Seções' })

test('the person chooses which apps stay in the menu, and it stays after a reload', async ({ page }) => {
  await page.goto('/?scene=day#/apps')
  await expect(bar(page).getByRole('link', { name: 'Fluxos' })).toBeVisible()
  await page.getByRole('button', { name: 'Arrumar o menu' }).click()
  await page.getByRole('button', { name: 'Remover Fluxos do menu' }).click()
  await expect(bar(page).getByRole('link', { name: 'Fluxos' })).toHaveCount(0)
  await page.reload()
  await expect(page.getByRole('main')).toBeVisible()
  await expect(bar(page).getByRole('link', { name: 'Rotinas' })).toBeVisible()
  await expect(bar(page).getByRole('link', { name: 'Fluxos' })).toHaveCount(0)
})

test('the advanced mode only brings more apps, and takes them back', async ({ page }) => {
  await page.goto('/?scene=day#/configuracoes/aparencia')
  await expect(page.getByRole('main')).toBeVisible()
  await expect(bar(page).getByRole('link', { name: 'Consumo' })).toHaveCount(0)
  await page.getByRole('switch', { name: 'Modo avançado' }).check()
  await expect(bar(page).getByRole('link', { name: 'Consumo' })).toBeVisible()
  await expect(bar(page).getByRole('link', { name: 'Início' })).toBeVisible()
  await page.getByRole('switch', { name: 'Modo avançado' }).uncheck()
  await expect(bar(page).getByRole('link', { name: 'Consumo' })).toHaveCount(0)
})

test('a flow going on is shown step by step, on the first screen and in its conversation', async ({ page }) => {
  await page.goto('/?scene=day')
  const flow = page.getByRole('region', { name: 'Viagem para Recife' })
  await expect(flow.getByRole('listitem')).toContainText(['Pesquisar', 'Conferir preço', 'Escolher', 'Adicionar à agenda'])
  await flow.getByRole('link', { name: 'Abrir' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Viagem para Recife' })).toBeVisible()
  await expect(page.getByRole('main').getByRole('listitem').filter({ hasText: 'Conferir preço' })).toBeVisible()
})
