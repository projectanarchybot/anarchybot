import { expect, type Page } from '@playwright/test'

export const trustCard = (page: Page) => page.getByRole('region', { name: 'O que faz sem perguntar' })
export const payDialog = (page: Page) => page.getByRole('dialog', { name: 'Rui pode pagar sozinho' })
export const receipt = (page: Page) => page.getByRole('region', { name: 'Paguei R$ 184,90' })

/** Opens the dialog of paying alone from Rui's page and fills it as the drawing has it. */
export async function fillPaying(page: Page) {
  // Until the server says how it stands, the button does nothing.
  await expect(trustCard(page).getByText('Desativado. Pagar é sempre com você')).toBeVisible()
  await trustCard(page).getByRole('button', { name: 'Mudar', exact: true }).click()
  const dialog = payDialog(page)
  await dialog.getByRole('switch', { name: 'Pagar sem perguntar' }).check()
  await dialog.getByRole('textbox', { name: 'Por compra' }).fill('300')
  await dialog.getByRole('textbox', { name: 'Por dia' }).fill('500')
  await dialog.getByRole('textbox', { name: 'Em quais sites' }).fill('mercado.exemplo.com')
}
