import { expect, type Page } from '@playwright/test'
import { problemsOf } from '../problems'
import { meetAssistant, said, say, test, type RealServer } from './server'

/** A conversation with the main bot already under way, so that what is typed next is read by itself. */
async function talking(page: Page, server: RealServer): Promise<void> {
  await meetAssistant(page, server)
  // The first turn reads the greeting too. After it, a message is read by itself, which is what
  // the imitated engine takes a command from.
  await say(page, 'echo oi')
  // Its answer is in the conversation: the next one is not typed on the first screen, which is leaving.
  await expect(said(page, 'oi')).toBeVisible()
  // Its words are seen before its turn is over, and only at rest is a simple request done without it.
  await expect(page.getByRole('button', { name: 'Parar Lia' })).toHaveCount(0)
}

test('the main bot changes the theme of this browser when asked, and it is undone', async ({ page, server }) => {
  const problems = problemsOf(page)
  await talking(page, server)

  await say(page, 'tool settings_change {"what":"theme","to":"dark"}')

  const root = page.locator('html')
  await expect(root).toHaveAttribute('data-theme', 'dark')
  await page.getByRole('button', { name: 'Desfazer: Tema: escuro' }).click()
  await expect(root).not.toHaveAttribute('data-theme')
  await expect(page.getByText('Desfeito')).toBeVisible()
  expect(problems).toEqual([])
})

test('a simple request is done without a bot, and undone', async ({ page, server }) => {
  const problems = problemsOf(page)
  await talking(page, server)

  await say(page, 'põe leite na lista')

  await expect(said(page, 'Anotado: leite está na lista Compras.')).toBeVisible()
  await page.getByRole('button', { name: 'Desfazer: leite' }).click()
  await expect(page.getByText('Desfeito')).toBeVisible()
  expect(problems).toEqual([])
})
