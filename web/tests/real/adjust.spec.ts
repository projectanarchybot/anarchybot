import { expect } from '@playwright/test'
import { problemsOf } from '../problems'
import { meetAssistant, said, say, test } from './server'

test('the main bot changes the theme of this browser when asked, and it is undone', async ({ page, server }) => {
  const problems = problemsOf(page)
  await meetAssistant(page, server)

  // The first turn reads the greeting too. After it, a message is read by itself, which is what
  // the imitated engine takes a command from.
  await say(page, 'echo oi')
  // Its answer is in the conversation: the next one is not typed on the first screen, which is leaving.
  await expect(said(page, 'oi')).toBeVisible()
  await say(page, 'tool settings_change {"what":"theme","to":"dark"}')

  const root = page.locator('html')
  await expect(root).toHaveAttribute('data-theme', 'dark')
  await page.getByRole('button', { name: 'Desfazer: Tema: escuro' }).click()
  await expect(root).not.toHaveAttribute('data-theme')
  await expect(page.getByText('Desfeito')).toBeVisible()
  expect(problems).toEqual([])
})
