import { expect, test, type Page } from '@playwright/test'
import { openPanel } from './conversationMenu'
import { demoApp } from './demoApp'
import { problemsOf } from './problems'

const panel = (page: Page) => page.getByRole('region', { name: 'Prévia do app' })
const frame = (page: Page) => panel(page).locator('iframe')

test('the app of the project is shown beside the conversation', async ({ page }) => {
  const problems = problemsOf(page)
  await demoApp(page)
  await page.goto('/?scene=still#/conversas')
  await openPanel(page, 'Prévia do app')
  // The app is listed by what it calls itself, and nobody types where it is.
  await expect(panel(page).getByRole('textbox')).toHaveCount(0)
  await panel(page).getByRole('button', { name: 'Agenda Fácil' }).click()
  await expect(frame(page).contentFrame().getByRole('heading', { name: 'Pagar consulta' })).toBeVisible()
  await expect(frame(page)).toHaveAttribute('sandbox', 'allow-scripts allow-same-origin allow-forms')

  // The name of what is shown leads back to the list.
  await panel(page).getByRole('button', { name: 'Agenda Fácil' }).click()
  await expect(frame(page)).toHaveCount(0)
  await panel(page).getByRole('button', { name: 'Agenda Fácil' }).last().click()
  await expect(frame(page)).toHaveAttribute('src', 'http://127.0.0.1:4174/')

  const phone = panel(page).getByRole('button', { name: 'Tamanho de celular' })
  await phone.click()
  await expect(phone).toHaveAttribute('aria-pressed', 'true')
  await expect(frame(page)).toHaveCSS('width', '320px')

  await panel(page).getByRole('button', { name: 'Fechar a prévia' }).click()
  await expect(panel(page)).toHaveCount(0)
  expect(problems).toEqual([])
})
