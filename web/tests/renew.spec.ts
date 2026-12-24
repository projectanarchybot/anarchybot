// A tab left open over an update of the server: it loads the new page by itself, and only when
// nothing would be lost by it.
import { expect, test, type Page } from '@playwright/test'
import { openConversation, type Server } from './imitated'
import { composer } from './steer'

/** Longer than the page takes to look again at whether it may load anew. */
const LOOKED_AGAIN_MS = 5000

const loadedOnce = (page: Page) => page.evaluate(() => Object.assign(window, { sameDocument: true }))
const sameDocument = (page: Page) => page.evaluate(() => 'sameDocument' in window)

/** The server restarts as a newer version, and the tab comes back to it with nothing left to wait for. */
async function updated(server: Server): Promise<void> {
  await server.drop()
  await server.next('start')
  server.send({ type: 'welcome', run: 'second', version: '99.0.0' })
  server.answerAll()
}

test('what is being written keeps the old page, and the new one is loaded once it is gone', async ({ page }) => {
  const server = await openConversation(page)
  await composer(page).fill('meio escrito')
  await loadedOnce(page)

  await updated(server)
  await page.waitForTimeout(LOOKED_AGAIN_MS)
  expect(await sameDocument(page)).toBe(true)
  await expect(composer(page)).toHaveValue('meio escrito')

  const loaded = page.waitForEvent('load')
  await composer(page).fill('')
  await loaded
  expect(await sameDocument(page)).toBe(false)
})

test('with nothing to lose the new page is loaded at once, and only once', async ({ page }) => {
  const server = await openConversation(page)
  await loadedOnce(page)

  const loaded = page.waitForEvent('load')
  await updated(server)
  await loaded
  expect(await sameDocument(page)).toBe(false)

  // The server still says that version, which this tab was already loaded again for.
  await loadedOnce(page)
  await server.next('start')
  server.send({ type: 'welcome', run: 'second', version: '99.0.0' })
  server.answerAll()
  await page.waitForTimeout(LOOKED_AGAIN_MS)
  expect(await sameDocument(page)).toBe(true)
})
