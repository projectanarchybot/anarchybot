/** What a person writes about themselves: the card of Configurações, its window, and where it then shows. */
import { expect, test, type Locator, type Page } from '@playwright/test'
import { givePhoto } from './chooser'
import { faultless, problemsOf } from './problems'
import { card, dialog } from './regions'

const you = (page: Page) => card(page, 'Você')
const written = (page: Page) => dialog(page, 'Você')
/** The person at the foot of the menu, and the wave behind them. */
const foot = (page: Page) => page.locator('footer')
const wave = (page: Page) => foot(page).locator('.shadow')

/** Goes on with the Tab key until it lands there. */
async function tabTo(page: Page, at: Locator) {
  for (let presses = 0; presses < 30; presses++) {
    if (await at.evaluate((one) => one === document.activeElement)) return
    await page.keyboard.press('Tab')
  }
  await expect(at).toBeFocused()
}

// Axe goes over the card and its windows in the pictures of the screens: once more here would
// only take the time of the flow.
test('the name, what the bots call them and a colour are written at once and shown in the menu', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still#/configuracoes/perfil')
  await expect(you(page)).toContainText('Qual é o seu nome?')

  await you(page).getByRole('button', { name: 'Dizer' }).click()
  await written(page).getByRole('textbox', { name: 'Seu nome' }).fill('Marina')
  await written(page).getByRole('textbox', { name: 'Como os bots chamam você' }).fill('Má')
  await written(page).getByRole('radio', { name: 'Violeta' }).check()
  await written(page).getByRole('button', { name: 'Salvar' }).click()

  await expect(written(page)).toHaveCount(0)
  await expect(you(page)).toContainText('Marina')
  await expect(you(page)).toContainText('Para os bots, Má')
  await expect(foot(page).getByRole('link', { name: 'Má', exact: true })).toBeVisible()

  // Who has a name keeps one, and closing gives up what was not saved.
  await you(page).getByRole('button', { name: 'Editar' }).click()
  await written(page).getByRole('textbox', { name: 'Seu nome' }).fill('')
  await written(page).getByRole('button', { name: 'Salvar' }).click()
  await expect(written(page).getByRole('alert')).toHaveText('Escreva o seu nome.')
  await page.keyboard.press('Escape')
  await expect(you(page)).toContainText('Marina')
  expect(problems).toEqual([])
})

test('a photo is adjusted and put by keys alone, taken to the menu and taken away', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still#/configuracoes/perfil')
  await you(page).getByRole('button', { name: 'Dizer' }).press('Enter')
  await givePhoto(page, 'someone')
  const adjust = dialog(page, 'Ajustar foto')
  const piece = adjust.getByRole('button', { name: /^Pedaço da foto/ })
  await expect(piece).toBeFocused()
  const nearer = adjust.getByRole('slider', { name: 'Aproximar ou afastar' })
  await piece.press('+')
  await piece.press('ArrowLeft')
  await expect.poll(() => nearer.inputValue()).toBe('1.15')
  await tabTo(page, adjust.getByRole('button', { name: 'Usar foto' }))
  await page.keyboard.press('Enter')

  await expect(written(page).getByRole('button', { name: 'Trocar foto' })).toBeFocused()
  await expect(written(page).getByRole('radiogroup')).toHaveCount(0)
  await tabTo(page, written(page).getByRole('textbox', { name: 'Seu nome' }))
  await page.keyboard.type('Marina')
  await tabTo(page, written(page).getByRole('button', { name: 'Salvar' }))
  await page.keyboard.press('Enter')
  await expect(written(page)).toHaveCount(0)
  await expect(you(page).locator('img')).toBeVisible()
  await expect(foot(page).locator('img')).toBeVisible()
  // The square sent is small.
  const side = await foot(page)
    .locator('img')
    .evaluate((img: HTMLImageElement) => [img.naturalWidth, img.naturalHeight])
  expect(side).toEqual([256, 256])

  await you(page).getByRole('button', { name: 'Editar' }).click()
  await written(page).getByRole('button', { name: 'Remover' }).click()
  await written(page).getByRole('button', { name: 'Salvar' }).click()
  await expect(you(page).locator('img')).toHaveCount(0)
  await expect(foot(page).locator('img')).toHaveCount(0)
  expect(problems).toEqual([])
})

test('a file that is no picture says so, and Escape goes back from the photo first', async ({ page }) => {
  await page.goto('/?scene=still#/configuracoes/perfil')
  await you(page).getByRole('button', { name: 'Dizer' }).click()
  await written(page).locator('input[type=file]').setInputFiles({ name: 'foto.png', mimeType: 'image/png', buffer: Buffer.from('not a picture') })
  await expect(written(page).getByRole('alert')).toContainText('Não foi possível abrir esta foto.')

  await givePhoto(page, 'white')
  await expect(dialog(page, 'Ajustar foto')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(written(page)).toBeVisible()
})

test('long names and emoji stay inside, on a phone too', async ({ page }) => {
  const problems = problemsOf(page)
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=still#/configuracoes/perfil')
  // Above the switch of the advanced way, as drawn.
  const [top, mode] = await Promise.all([you(page).boundingBox(), page.getByRole('switch', { name: /Modo avançado/ }).boundingBox()])
  expect(top!.y).toBeLessThan(mode!.y)
  await you(page).getByRole('button', { name: 'Dizer' }).click()
  await written(page).getByRole('textbox', { name: 'Seu nome' }).fill('🌻abcdefghijklmnopqrstuvwxyzabcdefghij')
  await written(page).getByRole('textbox', { name: 'Como os bots chamam você' }).fill('Maria Aparecida dos Santos Albuquerque')
  await written(page).getByRole('button', { name: 'Salvar' }).click()
  await expect(you(page)).toContainText('🌻')
  await faultless(page, problems)
})

test('who has a photo is drawn by it among the people', async ({ page }) => {
  await page.goto('/?scene=house#/configuracoes/perfil')
  await you(page).getByRole('button', { name: 'Editar' }).click()
  await givePhoto(page, 'black')
  await dialog(page, 'Ajustar foto').getByRole('button', { name: 'Usar foto' }).click()
  await written(page).getByRole('button', { name: 'Salvar' }).click()
  await page.getByRole('main').getByRole('link', { name: /^Pessoas/ }).click()
  await expect(page.getByRole('listitem').filter({ hasText: 'Rafa' }).locator('img')).toBeVisible()
  await expect(page.getByRole('listitem').filter({ hasText: 'Bia' }).locator('img')).toHaveCount(0)
})

test('the wave moves with what waits for the person, and stands still at rest and with less movement', async ({ page }) => {
  await page.goto('/?scene=day#/')
  await expect(wave(page)).toHaveClass(/\bwaiting\b/)
  await expect(wave(page)).toHaveCSS('box-shadow', 'none')
  const turning = () =>
    wave(page).evaluate((one) => one.getAnimations({ subtree: true }).filter((turn) => turn instanceof CSSAnimation && turn.playState === 'running').length)
  await expect.poll(turning).toBe(2)
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await expect.poll(turning).toBe(0)
  await page.emulateMedia({ reducedMotion: 'no-preference' })
  await page.goto('/?scene=hours#/')
  await expect(wave(page)).toHaveClass(/\bresting\b/)
  await expect.poll(turning).toBe(0)
})
