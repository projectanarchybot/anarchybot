import { expect } from '@playwright/test'
import { composer, say } from '../steer'
import { begin, createAgent, enter, settled, test } from './server'

test('a tall answer is folded and the conversation is jumped in, by the keyboard', async ({ page, server }) => {
  await enter(page, server)
  await createAgent(page, 'Nina')
  const tall = Array.from({ length: 70 }, (_, i) => `Trecho ${i + 1} do caminho.`).join('\n\n')
  await begin(page, `echo ${tall}`)
  await settled(page, 2)
  await say(page, 'echo Fica o da Aurora.')
  await settled(page, 4)
  // Seen being written here, it stays whole until the page is loaded again.
  await page.reload()
  await page.getByRole('button', { name: 'Ver tudo' }).press('Enter')
  await expect(page.getByText('Trecho 70 do caminho.').last()).toBeVisible()

  await composer(page).focus()
  await page.getByRole('button', { name: 'Mais opções' }).press('Enter')
  await page.getByRole('button', { name: 'Pular na conversa' }).press('Enter')
  await expect(page.getByRole('button', { name: /^echo Trecho 1/ })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.locator('article').first()).toBeFocused()
})
