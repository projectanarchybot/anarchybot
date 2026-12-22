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
  await panel(page).getByRole('button', { name: 'localhost:5173' }).click()
  await expect(frame(page).contentFrame().getByRole('heading', { name: 'Pagar consulta' })).toBeVisible()
  await expect(frame(page)).toHaveAttribute('sandbox', 'allow-scripts allow-same-origin allow-forms')

  const address = panel(page).getByRole('textbox', { name: 'Endereço do app' })
  await address.fill('evil.example/pay')
  await address.press('Enter')
  await expect(panel(page).getByRole('alert')).toContainText('Digite uma porta deste computador')
  await address.fill(':5173/pagar')
  await address.press('Enter')
  await expect(frame(page)).toHaveAttribute('src', 'http://127.0.0.1:4174/pagar')
  await expect(address).toHaveValue('localhost:5173/pagar')

  const phone = panel(page).getByRole('button', { name: 'Tamanho de celular' })
  await phone.click()
  await expect(phone).toHaveAttribute('aria-pressed', 'true')
  await expect(frame(page)).toHaveCSS('width', '320px')

  await panel(page).getByRole('button', { name: 'Fechar a prévia' }).click()
  await expect(panel(page)).toHaveCount(0)
  expect(problems).toEqual([])
})
