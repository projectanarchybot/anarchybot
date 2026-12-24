import { expect, test, type Page } from '@playwright/test'
import { FINGER } from './arranged'
import { atDrawingHour } from './drawingDay'
import { problemsOf } from './problems'
import { TALK } from './talking'

const at = (scene: string, hash = '#/conversa/presente') => `/?scene=still&voice=on&call=${scene}${hash}`
const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()
const hangUp = (page: Page) => page.getByRole('button', { name: 'Desligar' })

test('a bot that calls says who it is, and is answered', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto(at('ringing', '#/inicio'))
  const ringing = page.getByRole('dialog', { name: 'Dora está ligando' })
  await expect(ringing).toBeVisible()
  // Nothing of what about, until it is answered.
  await expect(ringing).not.toContainText('Presente')
  await press(page, 'Atender')
  await expect(page).toHaveURL(/#\/ligacao\/presente$/)
  await expect(ringing).toHaveCount(0)
  await expect(hangUp(page)).toBeVisible()
  expect(problems).toEqual([])
})

test('a call put off stops ringing, and Escape alone does not put it off', async ({ page }) => {
  await page.goto(at('ringing'))
  const ringing = page.getByRole('dialog', { name: 'Dora está ligando' })
  await page.keyboard.press('Escape')
  await expect(ringing).toBeVisible()
  await press(page, 'Agora não')
  await expect(ringing).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Ligar' })).toBeVisible()
})

test('a call on another device is brought to this one', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto(at('elsewhere'))
  const call = page.getByText('No computador').locator('..')
  // It began 3:12 ago, and goes on counting. A bot of the list may have written at that hour.
  await expect(call.getByText(/^3:[1-5]\d$/)).toBeVisible()
  await press(page, 'Trazer para cá')
  await expect(page).toHaveURL(/#\/ligacao\/presente$/)
  await expect(hangUp(page)).toBeVisible()
  expect(problems).toEqual([])
})

test('the screen is shown only while the person holds it on', async ({ page }) => {
  const problems = problemsOf(page)
  await page.addInitScript(TALK.screen)
  await page.goto(at('listening'))
  await press(page, 'Ligar')
  await press(page, 'Mostrar a tela')
  await expect(page.getByText('Você está mostrando a tela')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Mostrar a tela' })).toHaveAttribute('aria-pressed', 'true')
  await press(page, 'Parar')
  await expect(page.getByText('Você está mostrando a tela')).toHaveCount(0)
  expect(problems).toEqual([])
})

test.describe('on a phone', () => {
  test.use(FINGER)

  test('the camera takes the place of the screen, and a refusal is told', async ({ page }) => {
    await page.addInitScript(TALK.denyCamera)
    await page.goto(at('listening'))
    await press(page, 'Ligar')
    await expect(page.getByRole('button', { name: 'Mostrar a tela' })).toHaveCount(0)
    await press(page, 'Câmera')
    await expect(page.getByText('Sem acesso à câmera')).toBeVisible()
    await press(page, 'Ok')
    await expect(page.getByText('Sem acesso à câmera')).toHaveCount(0)
    await expect(hangUp(page)).toBeVisible()
  })
})

test('a voice is chosen on the page of the bot, with a sample', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still&voice=on#/agentes/dora')
  const voice = page.getByRole('combobox', { name: 'Voz' })
  await expect(voice).toHaveValue('eve')
  await voice.selectOption('mary')
  await expect(voice).toHaveValue('mary')
  await press(page, 'Ouvir a voz')
  await press(page, 'Salvar')
  await expect(page.getByRole('status').filter({ hasText: 'Salvo' })).toBeVisible()
  expect(problems).toEqual([])
})

test('a reminder of the agenda is marked to ring', async ({ page }) => {
  await atDrawingHour(page)
  await page.goto('/?scene=life&voice=on#/agenda')
  await press(page, 'Marcar algo')
  const form = page.getByRole('dialog', { name: 'Marcar algo' })
  await form.getByLabel('Nome', { exact: true }).fill('Tomar água')
  await form.getByRole('combobox').selectOption('')
  const ring = form.getByRole('switch', { name: /^Me ligar na hora/ })
  await ring.check()
  await expect(ring).toBeChecked()
  await form.getByRole('button', { name: 'Salvar' }).click()
  await expect(form).toHaveCount(0)
})
