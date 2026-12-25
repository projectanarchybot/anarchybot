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

export async function makeFolder(page: Page, name: string, from: Locator | Page = page): Promise<void> {
  await from.getByRole('button', { name: 'Novo canal' }).click()
  await make(page, page, 'Nova pasta', name)
}

/** The button that adds under the groups offers a new conversation, and gets the focus back after it. */
export const addButton = (page: Page) => page.getByRole('button', { name: 'Novo canal' })

export async function openNewConversation(page: Page): Promise<void> {
  await addButton(page).click()
  await page.getByRole('button', { name: 'Nova conversa' }).click()
}
