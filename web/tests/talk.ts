import type { Locator, Page } from '@playwright/test'

/** The message of this id, as it is on screen. */
export const messageOf = (page: Page, id: string): Locator => page.locator(`#message-${id}`)

/** Opens the menu of a message and presses one thing in it. */
export async function chooseIn(page: Page, message: Locator, name: string): Promise<void> {
  await message.hover()
  await message.getByRole('button', { name: 'Opções da mensagem' }).click()
  await page.getByRole('button', { name, exact: true }).click()
}
