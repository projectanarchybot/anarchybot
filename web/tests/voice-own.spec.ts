import { expect, test, type Page } from '@playwright/test'
import { faultless, problemsOf } from './problems'
import { composer } from './steer'
import { recorded, TALK, VOICE } from './talking'

const SETTINGS = '/?scene=still&voice=on#/configuracoes/aparencia'
/** As a person says it, with what the rules take out. */
const SAID = 'É... quero quero um vaso até duzentos reais.'
const CLEAN = 'Quero um vaso até duzentos reais.'

const mic = (page: Page) => page.getByRole('button', { name: 'Falar' })
const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()
/** How the person has the voice is behind the button of its row. */
async function opened(page: Page) {
  await page.goto(SETTINGS)
  await press(page, 'Ver a voz')
}

test('what was dictated loses its hesitations, and is put back as said by one touch', async ({ page }) => {
  await page.goto(`/?scene=still&voice=on&heard=${encodeURIComponent(SAID)}#/conversa/agenda`)
  await mic(page).click()
  await recorded(page)
  await press(page, 'Colocar no campo')
  await expect(composer(page)).toHaveValue(CLEAN)
  await press(page, 'Usar como foi dito')
  await expect(composer(page)).toHaveValue(SAID)
  await expect(page.getByRole('button', { name: 'Usar como foi dito' })).toHaveCount(0)
})

test('a message in audio can be heard before it goes, and goes only when sent', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  const problems = problemsOf(page)
  await page.goto(VOICE)
  await mic(page).click()
  await recorded(page)
  await press(page, 'Ouvir antes')
  await expect(page.getByText('Ainda não foi enviado.')).toBeVisible()
  await press(page, 'Tocar o áudio')
  await faultless(page, problems)
  // The arrow is black on its white circle in the dark theme too.
  await page.emulateMedia({ colorScheme: 'dark' })
  await expect(page.getByRole('button', { name: 'Enviar o áudio' })).toHaveCSS('color', 'rgb(16, 18, 20)')
  await press(page, 'Enviar o áudio')
  await expect(composer(page)).toBeVisible()
  await expect(page.getByRole('button', { name: 'Tocar o áudio' })).toBeVisible()
})

test('a message heard first can still be thrown away', async ({ page }) => {
  await page.goto(VOICE)
  await mic(page).click()
  await recorded(page)
  await press(page, 'Ouvir antes')
  await press(page, 'Descartar')
  await expect(composer(page)).toHaveValue('')
  await expect(page.getByRole('button', { name: 'Tocar o áudio' })).toHaveCount(0)
})

test('the card of the voice keeps how the person has it', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  const problems = problemsOf(page)
  await opened(page)
  const wait = page.getByRole('radiogroup', { name: 'Espera até você terminar' })
  await expect(wait.getByRole('radio', { name: 'Normal' })).toBeChecked()
  await wait.getByRole('radio', { name: 'Longa' }).check()
  await page.getByRole('radiogroup', { name: 'Velocidade da fala' }).getByRole('radio', { name: '1,25×' }).check()
  await faultless(page, problems)

  // Away and back: what is shown is asked of the server again.
  await page.evaluate(() => (location.hash = '#/'))
  await page.goBack()
  await press(page, 'Ver a voz')
  await expect(wait.getByRole('radio', { name: 'Longa' })).toBeChecked()
})

test('the microphone is tried with a bar, and let go when the trying stops', async ({ page }) => {
  await page.addInitScript(TALK.hum)
  await opened(page)
  await press(page, 'Testar')
  await expect(page.getByText('Fale: a barra mexe com o que o microfone ouve.')).toBeVisible()
  await press(page, 'Parar o teste')
  await expect(page.getByText('Fale: a barra mexe com o que o microfone ouve.')).toHaveCount(0)
})

test('a chosen microphone that is gone gives way to that of the system, and it is said', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('microphone', 'one-that-was-unplugged'))
  await page.goto(VOICE)
  await mic(page).click()
  await recorded(page)
  await expect(page.getByText('O microfone escolhido não está conectado. Em uso: o do sistema.')).toBeVisible()
})

test('by the keys, a dictation begins and ends', async ({ page }) => {
  await page.goto(VOICE)
  await composer(page).focus()
  await page.keyboard.press('Control+Shift+Space')
  await recorded(page)
  await page.keyboard.press('Control+Shift+Space')
  await expect(composer(page)).toHaveValue(/mãe/)
})

test('by the keys, the conversation of the next bot and back', async ({ page }) => {
  await page.goto(VOICE)
  await expect(composer(page)).toBeVisible()
  // From a bot's own conversation and back to it: the one opened here may be another of the same bot.
  const opened = page.url()
  await page.keyboard.press('Control+Shift+Period')
  await expect(page).not.toHaveURL(opened)
  const next = page.url()
  await page.keyboard.press('Control+Shift+Period')
  await expect(page).not.toHaveURL(next)
  await page.keyboard.press('Control+Shift+Comma')
  await expect(page).toHaveURL(next)
})

test('an answer is read by itself only for who asked for that', async ({ page }) => {
  await opened(page)
  await page.getByRole('switch', { name: 'Ler as respostas sozinho' }).click()
  // Within the page, so that the choice is still there: the demo keeps it while the tab does.
  await page.evaluate(() => (location.hash = '#/conversa/agenda'))
  await composer(page).fill('Marque uma conversa amanhã')
  await composer(page).press('Enter')
  await expect(page.getByRole('button', { name: 'Pausar', exact: true })).toBeVisible()
})
