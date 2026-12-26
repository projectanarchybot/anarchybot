import { expect, type Page } from '@playwright/test'
import type { Server } from './imitated'

export const composer = (page: Page) => page.getByRole('textbox', { name: 'Peça, anote ou pergunte' })

export async function say(page: Page, text: string) {
  await composer(page).fill(text)
  await composer(page).press('Enter')
}

/** Says `text` and has the server refuse it, as about something that is gone. */
export async function sayRefused(server: Server, page: Page, text: string) {
  await say(page, text)
  const sent = await server.reply('send', { error: 'gone', reason: 'missing' })
  await expect(page.getByRole('alert')).toHaveText('Não foi enviado. Isso não existe mais.')
  return sent
}

/** A conversation of the made-up project where nobody is at work yet. */
export const QUIET = '/?scene=still#/conversa/agenda'

/** Two frames: what arrived is on screen and in its place, as whoever scrolls sees it. */
export const painted = (page: Page) => page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))))
