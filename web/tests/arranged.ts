/** The lists a person puts in order, as the screen tests find and read them. */
import { expect, type Locator, type Page } from '@playwright/test'

export const contacts = (page: Page) => page.getByRole('navigation', { name: 'Conversas' })
export const botList = (page: Page) => contacts(page).getByRole('list', { name: 'Seus bots' })
export const groupList = (page: Page) => contacts(page).getByRole('list', { name: 'Grupos' })
export const appBar = (page: Page) => page.getByRole('navigation', { name: 'Seções' })

export const lineOf = (list: Locator, name: string) => list.getByRole('link', { name: new RegExp(`^${name}`) })
export const moreOf = (page: Page, name: string) => page.getByRole('button', { name: `Opções de ${name}` })
export const itemOf = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
export const said = (page: Page, text: string) => expect(page.getByRole('status').filter({ hasText: text })).toHaveCount(1)

/** The names of the lines, from the top. */
export const inOrder = (list: Locator, names: string[]) => expect(list.locator('li > a span.text-15')).toHaveText(names)

/** Opens what can be done with a line by its button, which comes with the pointer over the line. */
export async function openMore(page: Page, list: Locator, name: string): Promise<void> {
  await lineOf(list, name).hover()
  await moreOf(page, name).click()
}
