import type { Page } from '@playwright/test'

/** Makes a table of one column of text, from the page of the tables of a bot. */
export async function makeTable(page: Page, name: string, column: string): Promise<void> {
  await page.getByRole('button', { name: 'Nova tabela', exact: true }).click()
  const made = page.getByRole('dialog', { name: 'Nova tabela' })
  await made.getByRole('textbox', { name: 'Nome', exact: true }).fill(name)
  await made.getByRole('textbox', { name: 'Coluna 1' }).fill(column)
  await made.getByRole('button', { name: 'Criar' }).click()
}
