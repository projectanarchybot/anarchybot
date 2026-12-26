import type { Page } from '@playwright/test'

/** A row of the list that stays beside what is open. */
export const inList = (page: Page, name: string) => page.getByRole('main').getByRole('link', { name: new RegExp(name) })

/** Opens a row and waits until the page is at it: what is written before that is written on what was open, which then asks whether to lose it. */
export async function pick(page: Page, name: string): Promise<void> {
  const row = inList(page, name)
  const there = await row.getAttribute('href')
  await row.click()
  await page.waitForURL((url) => url.hash === there)
}
