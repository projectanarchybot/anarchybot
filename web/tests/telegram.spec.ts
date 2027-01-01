import { expect, test } from '@playwright/test'
import { disconnectTelegram } from './regions'

const THE_BOT = 'https://t.me/seu_time_bot?start=K7QM4XWP'
const SETTINGS = '#/configuracoes'

// Catches a screen that still asks the person for BotFather and a key, or that leaves the bot in
// Telegram without saying how to delete it.
test('Telegram is linked by one touch, with nothing to copy', async ({ page }) => {
  await page.goto(`/?scene=ties${SETTINGS}/aparencia`)
  // The simple mode, where nobody is shown a key.
  await page.getByRole('switch', { name: 'Modo avançado' }).uncheck()
  await page.goto(`/?scene=ties${SETTINGS}/avisos`)
  const form = await disconnectTelegram(page)

  await expect(form).toContainText('Para apagar @seu_time_bot também no Telegram')
  await expect(form.getByRole('link', { name: 'Apagar no Telegram' })).toHaveAttribute('href', 'https://t.me/BotFather?start=deletebot')
  await expect(form.getByLabel('Token do bot')).toHaveCount(0)
  await form.getByRole('button', { name: 'Conectar o Telegram' }).click()

  await expect(form.getByRole('link', { name: 'Conectar o Telegram' })).toHaveAttribute('href', THE_BOT)
  // No picture for a camera: the button alone opens the chat.
  await expect(form.getByRole('img')).toHaveCount(0)
  await expect(form).toContainText('toque em Iniciar e depois em Criar o meu bot')
  await expect(form).toContainText('pode solicitar a chave dele novamente')
  await expect(form).not.toContainText('BotFather')
})

// Catches a "Fechar" that does nothing in the advanced mode, where the field of a key is there too.
test('with the invitation on screen, Fechar closes in the advanced mode', async ({ page }) => {
  await page.goto(`/?scene=ties${SETTINGS}/avisos`)
  const form = await disconnectTelegram(page)
  await form.getByRole('button', { name: 'Conectar o Telegram' }).click()
  await expect(form.getByRole('link', { name: 'Conectar o Telegram' })).toBeVisible()
  await expect(form.getByLabel('Token do bot')).toBeVisible()

  const close = form.locator('button[type=submit]')
  await expect(close).toHaveText('Fechar')
  await close.click()
  await expect(form).toHaveCount(0)
})

// Catches the simple mode offering the old way where our bot is not offered.
test('without our bot, the simple mode says it is not there yet', async ({ page }) => {
  await page.goto(`/?scene=day${SETTINGS}/avisos`)
  const form = await disconnectTelegram(page)

  await expect(form).toContainText('Ainda não é possível conectar o Telegram por aqui.')
  await expect(form.getByLabel('Token do bot')).toHaveCount(0)
})
