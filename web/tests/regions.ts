import { expect, type Page } from '@playwright/test'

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

/** Ties a number of WhatsApp with what its page asks for, and returns its dialog, left open. */
export async function tieWhatsapp(page: Page) {
  await card(page, 'Onde avisar').getByRole('button', { name: /^WhatsApp/ }).click()
  const form = dialog(page, 'WhatsApp')
  await form.getByLabel('Identificação do número').fill('100000000000001')
  await form.getByLabel('Chave de acesso').fill('test-key')
  await form.getByLabel('Chave secreta do aplicativo').fill('test-secret')
  await page.keyboard.press('Enter')
  return form
}

/** Tries to link a service that only takes programs it knows, and returns its dialog as it says so. */
export async function refusedByFigma(page: Page) {
  await tile(page, 'Figma').click()
  const figma = dialog(page, 'Figma')
  await figma.getByRole('button', { name: 'Ligar', exact: true }).click()
  await expect(figma.getByRole('alert')).toContainText('só aceita programas que já conhece')
  return figma
}

/** Registers the bot of Discord in the store, and returns its dialog as it waits for the chat. */
export async function linkingDiscord(page: Page) {
  await tile(page, 'Discord').click()
  const discord = dialog(page, 'Discord')
  await expect(discord).toContainText('Falta o cadastro')
  await discord.getByLabel('Token do bot').fill('token-de-exemplo')
  await discord.getByRole('button', { name: 'Salvar' }).click()
  await expect(discord.getByRole('button', { name: '47', exact: true })).toBeVisible()
  return discord
}
