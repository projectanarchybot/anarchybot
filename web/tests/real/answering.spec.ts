import { expect } from '@playwright/test'
import { slowly, test } from './server'

test('the answer of the real server thinks, then writes, and stops still', async ({ page, server }) => {
  await slowly(page, server)
  await expect(page.locator('article').last().locator('.caret')).toHaveCount(1)
  await expect(page.getByText('Nina escrevendo', { exact: true })).toBeVisible()
  await page.getByRole('button', { name: 'Parar Nina' }).click()
  await expect(page.locator('.caret, .visor')).toHaveCount(0)
})
