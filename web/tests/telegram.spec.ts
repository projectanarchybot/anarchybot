import { expect, test, type Page } from '@playwright/test'
import { card, dialog } from './regions'

const THE_BOT = 'https://t.me/seu_time_bot?start=K7QM4XWP'
const SETTINGS = '#/configuracoes'

/** The dialog of Telegram once its bot is disconnected, in the scene opened. */
async function disconnected(page: Page) {
  await card(page, 'Onde avisar').getByRole('button', { name: /^Telegram/ }).click()
  const form = dialog(page, 'Telegram')
  await form.getByRole('button', { name: 'Desconectar' }).click()
  await dialog(page, 'Desconectar o Telegram?').getByRole('button', { name: 'Desconectar' }).click()
  return form
}

// Catches a screen that still asks the person for BotFather and a key, or that leaves the bot in
// Telegram without saying how to delete it.
test('Telegram is linked by one touch, with nothing to copy', async ({ page }) => {
  await page.goto(`/?scene=ties${SETTINGS}`)
  // The simple mode, where nobody is shown a key.
  await page.getByRole('switch', { name: 'Modo avançado' }).uncheck()
  await page.goto(`/?scene=ties${SETTINGS}/avisos`)
  const form = await disconnected(page)

  await expect(form).toContainText('Para apagar @seu_time_bot também no Telegram')
  await expect(form.getByRole('link', { name: 'Apagar no Telegram' })).toHaveAttribute('href', 'https://t.me/BotFather?start=deletebot')
  await expect(form.getByLabel('Token do bot')).toHaveCount(0)
  await form.getByRole('button', { name: 'Ligar o Telegram' }).click()

  await expect(form.getByRole('link', { name: 'Ligar o Telegram' })).toHaveAttribute('href', THE_BOT)
  await expect(form.getByRole('img', { name: 'Desenho que abre a conversa no Telegram' })).toBeVisible()
  await expect(form).toContainText('toque em Iniciar e depois em Criar o meu bot')
  await expect(form).toContainText('pode pedir a chave dele de novo')
  await expect(form).not.toContainText('BotFather')
})

// Catches the simple mode offering the old way where our bot is not offered.
test('without our bot, the simple mode says it is not there yet', async ({ page }) => {
  await page.goto(`/?scene=day${SETTINGS}/avisos`)
  const form = await disconnected(page)

  await expect(form).toContainText('Ainda não dá para ligar o Telegram por aqui.')
  await expect(form.getByLabel('Token do bot')).toHaveCount(0)
})
