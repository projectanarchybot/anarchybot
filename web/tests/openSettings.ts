import { expect, type Page } from '@playwright/test'

/**
 * Opens one section of the settings, by the address of the section or of one of its cards, and waits
 * for it to be on the screen.
 */
export async function openSettings(page: Page, part = '', query = 'scene=still'): Promise<void> {
  await page.goto(`/?${query}#/configuracoes${part && `/${part}`}`)
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
}
