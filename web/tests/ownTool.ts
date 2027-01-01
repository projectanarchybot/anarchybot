import { expect, type Locator, type Page } from '@playwright/test'

/** Writes a tool of the person on the settings and tries it, and returns the dialog, not saved yet. */
export async function tryOwnTool(page: Page, name: string, command: string): Promise<Locator> {
  const tools = page.getByRole('region', { name: 'Outras ferramentas' })
  await tools.getByRole('button', { name: 'Adicionar outra ferramenta' }).click()
  await page.getByRole('button', { name: /Uma ferramenta sua/ }).click()
  const own = page.getByRole('dialog', { name: 'Uma ferramenta sua' })
  await own.getByRole('textbox', { name: 'Nome' }).fill(name)
  await own.getByRole('textbox', { name: 'Comando' }).fill(command)
  await own.getByRole('button', { name: 'Testar' }).click()
  await expect(own.getByRole('status')).toContainText('pede permissão antes de agir')
  return own
}
