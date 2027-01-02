import { expect, type Page } from '@playwright/test'

export const card = (page: Page, name: string) => page.getByRole('region', { name })
/** The backups of the server, and not those it keeps elsewhere. */
export const backupCard = (page: Page) => page.getByRole('region', { name: 'Backup', exact: true })
export const dialog = (page: Page, name: string | RegExp) => page.getByRole('dialog', { name })

/** Opens what else the program has, behind the line of its version. */
export async function programOptions(page: Page) {
  await card(page, 'O programa').getByRole('button', { name: /^Versão/ }).click()
  return dialog(page, 'Opções do programa')
}

/** Opens the ways to restore and to download, behind "Restaurar". */
export async function backupOptions(page: Page) {
  await backupCard(page).getByRole('button', { name: 'Restaurar', exact: true }).click()
  return dialog(page, 'Restaurar e baixar')
}

/** Opens the copies to restore one of: "Restaurar", and then the door to them. */
export async function restoreCopies(page: Page) {
  await (await backupOptions(page)).getByRole('button', { name: /^Restaurar um backup/ }).click()
  return dialog(page, 'Restaurar um backup')
}

/** The card of a service in the store, by its name. */
export const tile = (page: Page, name: string) => page.getByRole('main').getByRole('button').filter({ has: page.getByText(name, { exact: true }) }).first()

/** From the installation of Kimi Code to the dialog that signs in to it, with its code on screen. */
export async function enterKimi(page: Page) {
  await dialog(page, 'Instalando o Kimi Code').getByRole('button', { name: 'Entrar' }).click()
  const entering = dialog(page, 'Entrar no Kimi Code')
  await expect(entering).toContainText('WXYZ-9K2Q')
  return entering
}

/** Disconnects the bot the demo comes with, and returns its dialog, left open. */
export async function disconnectTelegram(page: Page) {
  await card(page, 'Canais de aviso').getByRole('button', { name: /^Telegram/ }).click()
  const form = dialog(page, 'Telegram')
  await form.getByRole('button', { name: 'Desconectar' }).click()
  await dialog(page, 'Desconectar o Telegram?').getByRole('button', { name: 'Desconectar' }).click()
  return form
}

/** Ties a number of WhatsApp with what its page asks for, and returns its dialog, left open. */
export async function tieWhatsapp(page: Page) {
  await card(page, 'Canais de aviso').getByRole('button', { name: /^WhatsApp/ }).click()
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
  await figma.getByRole('button', { name: 'Conectar', exact: true }).click()
  await expect(figma.getByRole('alert')).toContainText('só aceita programas que já reconhece')
  return figma
}

/** Registers the bot in the window of its chat, which then waits with the numbers to tap. */
async function registerChat(page: Page, name: 'Discord' | 'Slack', tokens: string[]) {
  const chat = dialog(page, name)
  await expect(chat).toContainText('Falta o cadastro')
  for (const token of tokens) await chat.getByLabel(token).fill('token-de-exemplo')
  await chat.getByRole('button', { name: 'Salvar' }).click()
  await expect(chat.getByRole('button', { name: '47', exact: true })).toBeVisible()
  return chat
}

/** From the store. */
export async function linkingDiscord(page: Page) {
  await tile(page, 'Discord').click()
  return registerChat(page, 'Discord', ['Token do bot'])
}

/** From where notices go, in the settings: the store offers this bot once the service is registered. */
export async function linkingSlack(page: Page) {
  await card(page, 'Canais de aviso')
    .getByRole('button', { name: /^Slack/ })
    .click()
  return registerChat(page, 'Slack', ['Token do bot', 'Token do app'])
}

/** What an address looks like in the demo and in the tests: no screen shows one of the servers. */
export const ADDRESS = /exemplo\.com|localhost|127\.0\.0\.1/
