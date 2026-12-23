import { expect } from '@playwright/test'
import { openPanel } from '../conversationMenu'
import { problemsOf } from '../problems'
import { begin, createAgent, test, enter } from './server'

test('a command runs in a shell of the project, and what it wrote is there after a reload', async ({ page, server }) => {
  const problems = problemsOf(page)
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, 'echo oi')
  await openPanel(page, 'Terminal')
  const written = page.locator('.xterm-rows')
  await expect(page.getByRole('textbox', { name: 'Comando do terminal' })).toBeFocused()
  // The shell shows its prompt when it is up: PowerShell may take seconds, which are not the command's,
  // and a few more until it follows what is typed.
  await expect(written).toContainText(/[$#>%]/, { timeout: 10_000 })

  // Written in two parts, so that what is typed is not taken for what the command wrote.
  const where = process.platform === 'win32' ? 'Split-Path -Leaf $PWD' : 'basename "$PWD"'
  await page.keyboard.type(`echo mar''ker; ${where}\n`)
  await expect(written).toContainText('marker', { timeout: 15_000 })
  await expect(written).toContainText('loja')

  await page.reload()
  await openPanel(page, 'Terminal')
  await expect(written).toContainText('marker')
  await expect(page.getByRole('tab')).toHaveCount(1)
  expect(problems).toEqual([])
})
