import type { Locator, Page } from '@playwright/test'

/** Names what the button of `from` asks to make, and saves it. */
async function make(page: Page, from: Locator | Page, button: string, name: string): Promise<void> {
  await from.getByRole('button', { name: button }).click()
  const naming = page.getByRole('dialog', { name: button })
  await naming.getByRole('textbox', { name: 'Nome' }).fill(name)
  await naming.getByRole('button', { name: 'Salvar' }).click()
}

/** From the new conversation, of the agents chosen in it. */
export const saveGroup = (page: Page, name: string) => make(page, page, 'Salvar como grupo', name)

export const makeFolder = (page: Page, name: string, from: Locator | Page = page) => make(page, from, 'Nova pasta', name)
