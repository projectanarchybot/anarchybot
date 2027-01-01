import { expect } from '@playwright/test'
import { begin, createAgent, enter, settled, test } from './server'

test('what was said is found again, and the month tells who answered', async ({ page, server }) => {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, 'echo A cobrança saiu uma vez só.')
  // Only what was saved is searched.
  await settled(page, 2)

  await page.keyboard.press('Control+k')
  await page.getByRole('combobox', { name: 'Buscar nas conversas' }).fill('cobranca sai')
  await expect(page.getByRole('option')).toHaveCount(2)
  await page.keyboard.press('Enter')
  await expect(page.locator('article[data-found]')).toContainText('A cobrança saiu uma vez só.')

  await page.getByRole('link', { name: 'Consumo', exact: true }).click()
  await expect(page.getByRole('row', { name: /Nina/ }).getByRole('cell').first()).toHaveText('1')
})
