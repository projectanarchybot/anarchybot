import { type Page } from '@playwright/test'
import { card, dialog } from './regions'

/** Writes another server on the card of the settings, and gives the window it was written in. */
export async function keepServer(page: Page, name: string, address: string) {
  await card(page, 'Seus servidores').getByRole('button', { name: 'Pôr um servidor' }).click()
  const form = dialog(page, 'Pôr um servidor')
  await form.getByRole('textbox', { name: 'Nome' }).fill(name)
  await form.getByRole('textbox', { name: 'Endereço' }).fill(address)
  await form.getByRole('button', { name: 'Guardar' }).click()
  return form
}
