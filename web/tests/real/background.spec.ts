/** The background chosen belongs to the person: it follows them to every device, and is nobody else's. */
import { expect, type Page } from '@playwright/test'
import { changeBackground, givePhoto } from '../chooser'
import { problemsOf } from '../problems'
import { bringIn, createAgent, enter, test } from './server'

const scene = (page: Page) => page.locator('[data-scene]')
const home = (page: Page) => page.evaluate(() => (location.hash = '#/'))

test('a background chosen on one device is seen on the other, and by no other person', async ({ page, context, server, browser }) => {
  const problems = problemsOf(page)
  await enter(page, server)
  await createAgent(page, 'Nina')
  await home(page)
  const other = await context.newPage()
  await other.goto(`${new URL(server.link).origin}/#/`)
  await expect(scene(other)).toHaveAttribute('data-scene', 'mountains')
  const { bia, context: ofBia } = await bringIn(page, browser)

  await page.evaluate(() => (location.hash = '#/configuracoes/aparencia'))
  const window = await changeBackground(page)
  await givePhoto(page, 'white')
  await expect(window.getByRole('button', { name: 'Trocar foto' })).toBeVisible()
  await window.getByRole('button', { name: 'Salvar' }).click()
  await expect(window).toHaveCount(0)

  await expect(scene(other)).toHaveAttribute('data-scene', 'photo')
  const address = await other.locator('[data-scene] image').getAttribute('href')
  expect((await other.request.get(new URL(address!, server.link).href)).headers()['content-type']).toBe('image/webp')
  // Another person has their own, and is not given this photo.
  await home(bia)
  await expect(scene(bia)).toHaveAttribute('data-scene', 'mountains')
  expect((await bia.request.get(new URL(address!, server.link).href)).status()).toBe(404)
  await ofBia.close()
  expect(problems).toEqual([])
})
