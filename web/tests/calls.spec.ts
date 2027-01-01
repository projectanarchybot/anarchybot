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

/** Chooses one of what the call can do besides what is under the thumb. */
async function option(page: Page, name: string): Promise<void> {
  await press(page, 'Opções da ligação')
  await press(page, name)
}

const holdButton = (page: Page) => page.getByRole('button', { name: 'Segurar para falar', exact: true }).and(page.locator('[data-hold]'))

/** A call that is on, where only what is held is heard. */
async function holding(page: Page): Promise<void> {
  await page.goto(at('listening'))
  await press(page, 'Ligar')
  await expect(hangUp(page)).toBeVisible()
  await option(page, 'Segurar para falar')
  await expect(holdButton(page)).toBeVisible()
}

test('a call is recorded with one touch, and says so until stopped', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto(at('listening'))
  await press(page, 'Ligar')
  await option(page, 'Gravar a ligação')
  await expect(page.getByText(/^Gravando, 2:1\d$/)).toBeVisible()
  // Said to who does not see it, both when it begins and when it stops.
  const said = (text: string) => page.getByRole('status').filter({ hasText: text })
  await expect(said('Gravando a ligação')).toHaveCount(1)
  expect(problems).toEqual([])
  await press(page, 'Parar de gravar')
  await expect(page.getByText(/^Gravando,/)).toHaveCount(0)
  await expect(said('A gravação parou')).toHaveCount(1)
  // The keyboard stays in the call, though what was pressed went.
  await expect(page.locator('main [role="region"]').first()).toBeFocused()
})

test('the button and the space bar hold, and let go when the window does', async ({ page }) => {
  const problems = problemsOf(page)
  await holding(page)
  const button = holdButton(page)
  await expect(page.getByRole('button', { name: 'Microfone' })).toHaveCount(0)

  await button.hover()
  await page.mouse.down()
  await expect(button).toHaveAttribute('aria-pressed', 'true')
  await page.mouse.up()
  await expect(button).toHaveAttribute('aria-pressed', 'false')

  await button.blur()
  await page.keyboard.down('Space')
  await expect(button).toHaveAttribute('aria-pressed', 'true')
  await page.evaluate(() => window.dispatchEvent(new Event('blur')))
  await expect(button).toHaveAttribute('aria-pressed', 'false')
  await page.keyboard.up('Space')

  // Where the space bar writes, it only writes.
  await press(page, 'Escrever')
  const field = page.getByRole('textbox')
  await field.fill('oi')
  await field.press('Space')
  await expect(field).toHaveValue('oi ')
  await expect(button).toHaveAttribute('aria-pressed', 'false')
  expect(problems).toEqual([])

  // The choice is kept for the next call.
  await page.goto(at('listening'))
  await page.reload()
  await press(page, 'Ligar')
  await expect(holdButton(page)).toBeVisible()
})

test.describe('holding with a finger', () => {
  test.use(FINGER)

  test('the button to hold covers none of who is at work', async ({ page }) => {
    await holding(page)
    await expect(page.getByRole('region', { name: 'Enquanto vocês falam' })).toBeInViewport({ ratio: 1 })
  })

  test('a screen reader click holds, and another lets go', async ({ page }) => {
    const problems = problemsOf(page)
    await holding(page)
    const button = holdButton(page)
    await button.dispatchEvent('click')
    await expect(button).toHaveAttribute('aria-pressed', 'true')
    await button.dispatchEvent('click')
    await expect(button).toHaveAttribute('aria-pressed', 'false')
    expect(problems).toEqual([])
  })
})

test('the screen of the bot opens by itself, closes, and is asked for again', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto(at('site'))
  await press(page, 'Ligar')
  const screen = page.getByRole('region', { name: 'Tela de Dora' })
  await expect(screen).toBeVisible()
  expect(problems).toEqual([])
  await screen.getByRole('button', { name: 'Fechar' }).click()
  // Closed, nothing draws.
  await expect(page.locator('main canvas')).toHaveCount(0)
  await option(page, 'Ver a tela')
  await expect(screen).toBeVisible()
})

test('a recording stays in the conversation, with what was said, until taken out', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto(at('recorded'))
  const card = page.getByRole('region', { name: 'Ligação com Dora' })
  await expect(card).toContainText('6 minutos')
  await expect(card.getByRole('button', { name: 'Tocar o áudio' })).toBeVisible()
  await card.getByRole('button', { name: 'Mais opções da gravação' }).click()
  await card.getByRole('button', { name: 'Ver o que foi dito' }).click()
  await expect(card).toContainText('Marina: Ela gosta de planta.')
  expect(problems).toEqual([])
  await card.getByRole('button', { name: 'Mais opções da gravação' }).click()
  await card.getByRole('button', { name: 'Apagar', exact: true }).click()
  await expect(card).toHaveCount(0)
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
