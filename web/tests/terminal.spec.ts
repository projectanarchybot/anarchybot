import { expect, test, type Page } from '@playwright/test'
import { openPanel } from './conversationMenu'
import { problemsOf } from './problems'

const panel = (page: Page) => page.getByRole('region', { name: 'Terminal' })
const written = (page: Page) => panel(page).locator('.xterm-rows')

test('a terminal shows colours under the policy of the page, takes keys and lets them go', async ({ page }) => {
  // What the policy refuses is told in the console.
  const problems = problemsOf(page)
  // Where colours that change in no time once were all read as the first.
  await page.emulateMedia({ colorScheme: 'light', reducedMotion: 'reduce' })
  await page.goto('/?scene=still#/conversas')
  await openPanel(page, 'Terminal')
  await expect(written(page)).toContainText('test result: ok. 38 passed')
  // Dark in the light theme too, the panel and what the emulator paints.
  for (const painted of [panel(page), panel(page).locator('.xterm-scrollable-element')]) {
    await expect(painted).toHaveCSS('background-color', 'rgb(8, 9, 10)')
  }
  const colorOf = (text: string) => written(page).getByText(text).first().evaluate((element) => getComputedStyle(element).color)
  expect(await colorOf('checkout::valor_mudou')).not.toBe(await colorOf('test result'))

  await page.keyboard.type('ls')
  await expect(written(page)).toContainText('$ ls')

  const tab = panel(page).getByRole('tab', { name: 'Seu terminal' })
  await page.keyboard.press('Control+Shift+X')
  await expect(tab).toBeFocused()

  await panel(page).getByRole('button', { name: 'Novo terminal' }).click()
  await expect(panel(page).getByRole('tab')).toHaveCount(2)
  await panel(page).getByRole('button', { name: 'Encerrar Terminal 2' }).click()
  await expect(panel(page).getByRole('tab')).toHaveCount(1)

  await panel(page).getByRole('button', { name: 'Fechar o terminal' }).click()
  await expect(panel(page)).toHaveCount(0)
  expect(await page.evaluate(() => document.adoptedStyleSheets.length), 'no sheet is left behind').toBe(0)
  expect(problems).toEqual([])
})

test('the terminal can be turned off in the settings', async ({ page }) => {
  await page.goto('/?scene=still#/configuracoes/servidor')
  const setting = page.getByRole('switch', { name: /Terminal no navegador/ })
  await expect(setting).toBeChecked()
  await setting.click()
  await expect(setting).not.toBeChecked()

  await page.evaluate(() => (location.hash = '#/conversa/pix'))
  await openPanel(page, 'Terminal')
  await expect(panel(page)).toContainText('O terminal está desativado')
  await expect(panel(page).getByRole('link', { name: 'Ativar nas configurações' })).toBeVisible()
})

test('on a phone the terminal is a screen of its own', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=still#/conversa/pix')
  await openPanel(page, 'Terminal')
  await expect(written(page)).toContainText('cargo test')
  await panel(page).getByRole('button', { name: 'Voltar' }).click()
  await expect(page.getByRole('textbox', { name: 'Peça, anote ou pergunte' })).toBeVisible()
})
