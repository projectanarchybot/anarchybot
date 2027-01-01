import type { Page } from '@playwright/test'

export const card = (page: Page, name: string) => page.getByRole('region', { name })
export const dialog = (page: Page, name: string | RegExp) => page.getByRole('dialog', { name })

/** The card of a service in the store, by its name. */
export const tile = (page: Page, name: string) => page.getByRole('main').getByRole('button').filter({ has: page.getByText(name, { exact: true }) }).first()

/** Disconnects the bot the demo comes with, and returns its dialog, left open. */
export async function disconnectTelegram(page: Page) {
  await card(page, 'Onde avisar').getByRole('button', { name: /^Telegram/ }).click()
  const form = dialog(page, 'Telegram')
  await form.getByRole('button', { name: 'Desconectar' }).click()
  await dialog(page, 'Desconectar o Telegram?').getByRole('button', { name: 'Desconectar' }).click()
  return form
}
