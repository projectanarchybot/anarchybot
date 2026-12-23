import { expect, type Page } from '@playwright/test'

/** Opens the file under an answer and then the list of where it came from, which must have this link. */
export async function opensWithSources(page: Page, sources: string, link: string, url: string): Promise<void> {
  await page.getByRole('button', { name: 'Abrir', exact: true }).click()
  const opened = page.getByRole('dialog', { name: 'Pousadas em Recife' })
  await expect(opened.getByRole('cell', { name: 'Pousada do Sol' })).toBeVisible()
  await opened.getByRole('button', { name: 'Fechar' }).click()

  await page.getByRole('button', { name: sources }).click()
  await expect(page.getByRole('link', { name: link })).toHaveAttribute('href', url)
}

/** What a test stands for the server with when a sheet of six formats is read: its table. */
export const SHEET = { contentType: 'text/plain', body: '| Pousada | Preço |\n| --- | --- |\n| Pousada do Sol | R$ 370 |\n' }
