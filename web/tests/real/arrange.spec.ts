import { expect, type Page } from '@playwright/test'
import { appBar, botList, inOrder, itemOf, openMore } from '../arranged'
import { problemsOf } from '../problems'
import { createAgent, enter, meetAssistant, say, test } from './server'

const chats = (page: Page) => page.evaluate(() => (location.hash = '#/conversas'))

test('what is pinned in one tab is seen in the other, and a move asked in words is undone', async ({ page, context, server }) => {
  const problems = problemsOf(page)
  await meetAssistant(page, server)
  // Loading the page again before the main bot exists would lose the asking for it.
  await chats(page)
  await inOrder(botList(page), ['Lia'])
  // Where the form of a new bot opens what it made.
  await enter(page, server)
  await createAgent(page, 'Nina')
  await createAgent(page, 'Tobias')

  const other = await context.newPage()
  await other.goto(`${new URL(server.link).origin}/#/conversas`)
  await inOrder(botList(other), ['Lia', 'Nina', 'Tobias'])

  await chats(page)
  await openMore(page, botList(page), 'Tobias')
  await itemOf(page, 'Fixar no topo').click()
  await inOrder(botList(page), ['Lia', 'Tobias', 'Nina'])
  await inOrder(botList(other), ['Lia', 'Tobias', 'Nina'])

  await botList(page).getByRole('link', { name: /^Lia/ }).click()
  // The first turn reads the greeting too; after it a message is read by itself.
  await say(page, 'echo oi')
  await expect(page.locator('article').last()).toContainText(/echo oi\s*<\/message>/)
  await say(page, 'tool settings_change {"what":"pin","to":"on","which":"Nina"}')
  await expect(page.getByText('Era o terceiro da lista')).toBeVisible()
  await inOrder(botList(other), ['Lia', 'Tobias', 'Nina'])
  await expect(botList(other).getByRole('link', { name: /^Nina/ })).toContainText('fixado')

  await page.getByRole('button', { name: 'Desfazer: Nina: fixado' }).click()
  await expect(botList(other).getByRole('link', { name: /^Nina/ })).not.toContainText('fixado')
  expect(problems).toEqual([])
})

test('the menu a browser had chosen is kept for the person', async ({ page, context, server }) => {
  const problems = problemsOf(page)
  await page.addInitScript(() => localStorage.setItem('anarchy.bar', JSON.stringify(['conversas', 'fluxos', 'quadro'])))
  // The bar of apps is the folded menu, in every tab of this browser.
  await context.addInitScript(() => localStorage.setItem('folded', 'yes'))
  await meetAssistant(page, server)
  const chosen = ['Conversas', 'Fluxos', 'Quadro']
  await expect(appBar(page).locator('li > a')).toContainText(chosen)

  // Another browser, with nothing chosen of its own, gets it from the server.
  const other = await context.newPage()
  await other.goto(`${new URL(server.link).origin}/#/conversas`)
  await other.evaluate(() => localStorage.removeItem('anarchy.bar'))
  await other.reload()
  await expect(appBar(other).locator('li > a')).toContainText(chosen)
  await expect(appBar(other).getByRole('link', { name: 'Rotinas' })).toHaveCount(0)
  expect(problems).toEqual([])
})
