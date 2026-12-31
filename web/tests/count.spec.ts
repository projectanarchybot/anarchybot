import { expect, test, type Page } from '@playwright/test'
import { openConversation, workspace } from './imitated'

/** The counter of the installed app, imitated: what it was last told, where 0 is a counter taken off. */
const counted = (page: Page) => page.evaluate(() => (window as unknown as { badge?: number }).badge)

test('how many wait is on the tab and on the icon of the app, up and back to none', async ({ page }) => {
  await page.addInitScript(() => {
    const tell = (count: number) => Promise.resolve(void Object.assign(window, { badge: count }))
    Object.defineProperties(navigator, { setAppBadge: { value: tell }, clearAppBadge: { value: () => tell(0) } })
  })
  const server = await openConversation(page)
  await expect(page).toHaveTitle(/^[^(].*anarchy$/)
  await expect.poll(() => counted(page)).toBe(0)

  // Two conversations that something happened in after this page was opened, and are not on screen.
  const updatedAt = await page.evaluate(() => Date.now())
  const news = ['c2', 'c3'].map((id) => ({ id, title: id, agentIds: ['nina'], latest: 'Agora', updatedAt }))
  server.send({ type: 'workspace', workspace: { ...workspace, conversations: [...workspace.conversations, ...news] } })
  await expect(page).toHaveTitle(/^\(2\) .*anarchy$/)
  await expect.poll(() => counted(page)).toBe(2)

  // Looked at in another place, they stop counting here.
  server.send({ type: 'looked', conversationId: 'c2' })
  await expect(page).toHaveTitle(/^\(1\) .*anarchy$/)
  server.send({ type: 'looked', conversationId: 'c3' })
  await expect(page).toHaveTitle(/^[^(].*anarchy$/)
  await expect.poll(() => counted(page)).toBe(0)
})
