/** The background of the menu: choosing it, the person's photo, and that what is written over it reads. */
import { expect, test, type Page } from '@playwright/test'
import { SCENES, type Scene } from '../src/lib/protocol'
import { contacts, folded } from './arranged'
import { changeBackground, givePhoto } from './chooser'
import { faultless, problemsOf } from './problems'
import { contrasts } from './readable'

const scene = (page: Page) => page.locator('[data-scene]')
const NOON = '2026-12-22T12:00:00-03:00'
const NIGHT = '2026-12-22T22:00:00-03:00'

async function chooser(page: Page) {
  await page.getByRole('link', { name: 'Configurações', exact: true }).click()
  return changeBackground(page)
}

test('the menu shows the choice while the window is open, and only saving keeps it', async ({ page }) => {
  // Every rule of access is read over the whole screen, which a busy machine takes long to do.
  test.slow()
  const problems = problemsOf(page)
  await page.clock.setFixedTime(NOON)
  await page.goto('/?scene=day#/')
  await expect(scene(page)).toHaveAttribute('data-scene', 'mountains')
  let window = await chooser(page)
  await expect(window.getByRole('radio', { name: 'No Início inteiro' })).toBeChecked()
  await expect(window.getByRole('radio', { name: 'Serra com neve' })).toBeChecked()
  await faultless(page, problems)

  await window.getByRole('radio', { name: 'Mar aberto' }).check()
  await expect(scene(page)).toHaveAttribute('data-scene', 'sea')
  await window.getByRole('button', { name: 'Cancelar' }).click()
  await expect(scene(page)).toHaveAttribute('data-scene', 'mountains')

  window = await changeBackground(page)
  // The arrows go from one scene to the next, as in any group of choices.
  await window.getByRole('radio', { name: 'Serra com neve' }).press('ArrowRight')
  await expect(window.getByRole('radio', { name: 'Cidade à noite' })).toBeChecked()
  await window.getByRole('radio', { name: 'No topo do menu' }).check()
  await window.getByRole('button', { name: 'Salvar' }).click()
  await expect(window).toHaveCount(0)
  await expect(page.getByRole('region', { name: 'Fundo' })).toContainText('Cidade à noite · No topo do menu')
  await expect(scene(page)).toHaveAttribute('data-scene', 'city')

  await page.reload()
  await expect(scene(page)).toHaveAttribute('data-scene', 'city')
  await expect(page.locator('html')).toHaveAttribute('data-way', 'top')

  window = await changeBackground(page)
  await window.getByRole('switch', { name: 'Sem fundo' }).check()
  await expect(scene(page)).toHaveCount(0)
  await expect(page.locator('html')).toHaveAttribute('data-menu', 'plain')
  await page.keyboard.press('Escape')
  await expect(scene(page)).toHaveAttribute('data-scene', 'city')
  expect(problems).toEqual([])
})

test('on a phone the window is a sheet, and the screen of conversations has the scene', async ({ page }) => {
  const problems = problemsOf(page)
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=day#/configuracoes/aparencia')
  const window = await changeBackground(page)
  await window.getByRole('radio', { name: 'No topo do menu' }).check()
  await faultless(page, problems)
  await window.getByRole('button', { name: 'Salvar' }).click()
  await page.evaluate(() => (location.hash = '#/conversas'))
  await expect(scene(page)).toHaveCount(1)
  await expect(contacts(page)).toBeVisible()
  await faultless(page, problems)
})

test('with the scene behind Início, the folded bar is still read and a phone keeps its tabs', async ({ page }) => {
  const problems = problemsOf(page)
  await page.clock.setFixedTime(NIGHT)
  await folded(page)
  await page.setViewportSize({ width: 1024, height: 768 })
  await page.goto('/?scene=day#/')
  await expect(scene(page)).toHaveAttribute('data-scene', 'mountains')
  const sections = page.getByRole('navigation', { name: 'Seções' })
  // Its names are not read on the picture: the bar has a colour of its own.
  await expect(sections).not.toHaveCSS('background-color', 'rgba(0, 0, 0, 0)')
  await page.setViewportSize({ width: 390, height: 844 })
  await expect(sections).toBeInViewport({ ratio: 1 })
  await expect(scene(page)).toBeInViewport()
  expect(problems).toEqual([])
})

const WAYS = ['No topo do menu', 'No menu inteiro', 'No Início inteiro']

for (const fill of ['white', 'black', 'noise'] as const) {
  test(`what is written over a ${fill} photo reads`, async ({ page }) => {
    test.slow()
    const problems = problemsOf(page)
    await page.goto('/?scene=day#/')
    let window = await chooser(page)
    await givePhoto(page, fill)
    // Noise is the worst there is to make small, and a machine of the tests takes its time.
    await expect(window.getByRole('button', { name: 'Trocar foto' })).toBeVisible({ timeout: 15_000 })
    await window.getByRole('button', { name: 'Salvar' }).click()
    await expect(window).toHaveCount(0)
    for (const way of WAYS) {
      window = await changeBackground(page)
      await window.getByRole('radio', { name: way }).check()
      await window.getByRole('button', { name: 'Salvar' }).click()
      await page.getByRole('link', { name: 'Início' }).click()
      await expect(scene(page)).toHaveAttribute('data-scene', 'photo')
      expect(await contrasts(page), way).toEqual([])
      await page.getByRole('link', { name: 'Configurações', exact: true }).click()
    }
    window = await changeBackground(page)
    await window.getByRole('button', { name: 'Remover foto' }).click()
    await window.getByRole('button', { name: 'Salvar' }).click()
    await expect(scene(page)).toHaveAttribute('data-scene', 'mountains')
    expect(problems).toEqual([])
  })
}

const DRAWN: Scene[] = SCENES.filter((one) => one !== 'photo')

for (const one of DRAWN) {
  test(`what is written over ${one} reads, by day and by night`, async ({ page }) => {
    test.slow()
    for (const way of ['top', 'menu', 'home'] as const) {
      for (const time of [NOON, NIGHT]) {
        await page.clock.setFixedTime(time)
        await page.goto('/?scene=day#/')
        await page.evaluate((kept) => localStorage.setItem('background', kept), JSON.stringify({ way, scene: one, hour: true, daily: false, plain: false }))
        await page.reload()
        await expect(scene(page)).toHaveAttribute('data-scene', one)
        expect(await contrasts(page), `${way} at ${time}`).toEqual([])
      }
    }
  })
}
