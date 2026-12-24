import { expect, type Locator, type Page } from '@playwright/test'

/** The name of a conversation with one bot, which is the way to its other subjects. */
export const nameButton = (page: Page): Locator => page.getByRole('heading', { level: 1 }).getByRole('button')

/** Chooses one thing in the menu of the conversation on screen. */
export async function inMenu(page: Page, name: string | RegExp): Promise<void> {
  await page.getByRole('button', { name: 'Mais opções' }).click()
  await page.getByRole('button', { name, exact: true }).click()
}

/** Opens a panel from the menu of the conversation on screen. */
export async function openPanel(page: Page, name: 'Terminal' | 'Prévia do app'): Promise<void> {
  await inMenu(page, name)
  await expect(page.getByRole('region', { name })).toBeVisible()
}

/** Opens the models of Nina by the name of the conversation, and gives the list of them. */
export async function openModels(page: Page): Promise<Locator> {
  await nameButton(page).click()
  await page.getByRole('button', { name: /^Modelo / }).click()
  return page.getByRole('dialog', { name: 'Modelo de Nina' })
}

/** Asks apart from the conversation, and gives the panel where the answers come. */
export async function askApart(page: Page, ...questions: string[]): Promise<Locator> {
  await inMenu(page, /^Pergunta à parte/)
  const aside = page.getByRole('dialog', { name: 'Pergunta à parte' })
  const field = aside.getByRole('textbox', { name: 'Pergunte sem entrar na conversa' })
  for (const question of questions) {
    await field.fill(question)
    await field.press('Enter')
  }
  return aside
}
