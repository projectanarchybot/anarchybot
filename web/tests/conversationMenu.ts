import { expect, type Page } from '@playwright/test'

/** Opens a panel from the menu of the conversation on screen. */
export async function openPanel(page: Page, name: 'Terminal' | 'Prévia do app'): Promise<void> {
  await page.getByRole('button', { name: 'Mais opções' }).click()
  await page.getByRole('button', { name, exact: true }).click()
  await expect(page.getByRole('region', { name })).toBeVisible()
}
