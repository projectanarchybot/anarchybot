import { expect, test, type Page } from '@playwright/test'

/** A day far enough into a month for a forecast. */
const NOW = '2026-12-22T14:33:00-03:00'

async function openUsage(page: Page) {
  await page.clock.setFixedTime(NOW)
  await page.goto('/?scene=still#/uso')
  await expect(page.getByRole('heading', { level: 1, name: 'Consumo' })).toBeVisible()
}

const chart = (page: Page) => page.getByRole('slider', { name: 'Por dia' })

test('the month shows what was spent, where it goes and who spent it', async ({ page }) => {
  await openUsage(page)
  const main = page.getByRole('main')
  await expect(main).toContainText(/US\$\s18,40\s*de 50/)
  await expect(main).toContainText(/US\$\s26\s*Dentro do limite/)
  await expect(main).toContainText('82%')
  const nina = page.getByRole('row', { name: /Nina/ })
  await expect(nina).toContainText('64')
  await expect(nina).toContainText('3 h 12')
  await expect(nina).toContainText('91%')
  await expect(page.getByRole('row', { name: /Dora/ })).toContainText('Sem limite')
  await expect(page.getByRole('link', { name: 'Consumo', exact: true })).toHaveAttribute('aria-current', 'page')
})

test('each day is told under the pointer and by the arrows', async ({ page }) => {
  await openUsage(page)
  await expect(chart(page)).toHaveAttribute('aria-valuetext', /^Hoje, 22: US\$/)
  await chart(page).press('Home')
  await expect(chart(page)).toHaveAttribute('aria-valuetext', /^1 de dez\.: US\$/)
  await chart(page).press('ArrowRight')
  await expect(chart(page)).toHaveAttribute('aria-valuenow', '2')
  await chart(page).hover({ position: { x: 2, y: 100 } })
  await expect(page.getByRole('main')).toContainText(/1 de dez\.: US\$|2 de dez\.: US\$/)
  await expect(page.getByRole('table', { name: 'Por dia' }).getByRole('row')).toHaveCount(23)
})

test('earlier months have no forecast, mark estimates and put the deleted agents together', async ({ page }) => {
  await openUsage(page)
  await expect(page.getByRole('button', { name: 'Mês seguinte' })).toBeDisabled()
  await page.getByRole('button', { name: 'Mês anterior' }).click()
  await expect(page.getByRole('main').getByRole('status')).toHaveText('Novembro')
  await expect(page.getByRole('row', { name: /Bots apagados/ })).toContainText(/US\$\s2/)
  await expect(page.getByRole('row', { name: /Tobias/ })).toContainText('(estimado)')
  await expect(page.getByRole('main')).not.toContainText('neste ritmo')
  await expect(page.getByRole('main')).not.toContainText('Texto reaproveitado')
})

test('on the phone, it is reached through the page of apps, with a list of months', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.clock.setFixedTime(NOW)
  await page.goto('/?scene=still#/conversas')
  await page.getByRole('link', { name: 'Apps' }).click()
  await expect(page.getByRole('listitem').filter({ hasText: 'Consumo' })).toContainText(/em dezembro/)
  await page.getByRole('link', { name: 'Consumo', exact: true }).click()
  await expect(page.getByRole('main')).toContainText(/Neste ritmo, US\$\s26 até o fim do mês/)
  await expect(page.getByRole('listitem').filter({ hasText: 'Nina' })).toContainText('64 respostas, 91% do limite')
  await expect(page.getByRole('link', { name: 'Apps' })).toHaveAttribute('aria-current', 'page')
  await page.getByRole('combobox', { name: 'Mês' }).selectOption('1')
  await expect(page.getByRole('main')).toContainText('Bots apagados')
  await page.getByRole('link', { name: 'Voltar' }).click()
  await page.getByRole('link', { name: 'Configurações' }).click()
  await page.getByRole('link', { name: 'Voltar' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Apps' })).toBeVisible()
})
