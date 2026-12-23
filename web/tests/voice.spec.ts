import { expect, test, type Page } from '@playwright/test'
import { problemsOf } from './problems'
import { composer } from './steer'
import { answeredAloud, speak, TALK, VOICE } from './talking'

const HEARD = 'Quero dar um presente para minha mãe até duzentos reais, ela gosta de planta.'

const mic = (page: Page) => page.getByRole('button', { name: 'Falar' })
const press = (page: Page, name: string) => page.getByRole('button', { name }).click()
/** Once something was recorded: a press right away would send nothing. */
const recorded = (page: Page) => expect(page.getByText('0:01')).toBeVisible()

test('where the server cannot hear, there is no microphone and the arrow stays', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=still#/conversa/agenda')
  await expect(page.getByRole('button', { name: 'Enviar' })).toBeVisible()
  await expect(mic(page)).toHaveCount(0)
})

test('the voice is turned on from the microphone, after a yes', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still&voice=off#/conversa/agenda')
  await mic(page).click()
  const dialog = page.getByRole('dialog', { name: 'Voz' })
  await expect(dialog).toContainText('640 MB')
  await expect(dialog).toContainText('CC-BY-4.0')
  await dialog.getByRole('button', { name: 'Agora não' }).click()
  await expect(dialog).toHaveCount(0)

  await mic(page).click()
  await dialog.getByRole('button', { name: 'Baixar e ligar' }).click()
  await expect(dialog.getByRole('progressbar')).toBeVisible()
  await expect(dialog.getByText('A voz está ligada.')).toBeVisible()
  await dialog.getByRole('button', { name: 'Voltar' }).click()
  await mic(page).click()
  await expect(page.getByText('Toque no certo para pôr no campo, sem enviar.')).toBeVisible()
  expect(problems).toEqual([])
})

test('holding the microphone sends what was said, which is played back above its words', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto(VOICE)
  await speak(page)
  await expect(page.getByText(HEARD)).toBeVisible()
  await press(page, 'Tocar o áudio')
  await expect(page.getByRole('button', { name: 'Pausar' })).toBeVisible()
  await expect(composer(page)).toHaveValue('')
  expect(problems).toEqual([])
})

test('a tap puts what is said in the field, and sends nothing', async ({ page }) => {
  await page.goto(VOICE)
  await composer(page).fill('Lembrete:')
  await mic(page).click()
  await recorded(page)
  await press(page, 'Pôr no campo')
  await expect(composer(page)).toHaveValue(`Lembrete: ${HEARD}`)
  await expect(page.getByRole('button', { name: 'Tocar o áudio' })).toHaveCount(0)
})

test('by the keyboard, what is said can also go as audio', async ({ page }) => {
  await page.goto(VOICE)
  await mic(page).press('Enter')
  await recorded(page)
  await press(page, 'Enviar como áudio')
  await expect(page.getByRole('button', { name: 'Tocar o áudio' })).toBeVisible()
})

test('a recording is thrown away by the button and by Escape', async ({ page }) => {
  await page.goto(VOICE)
  await mic(page).click()
  await press(page, 'Jogar fora')
  await expect(composer(page)).toBeVisible()
  await mic(page).click()
  await page.keyboard.press('Escape')
  await expect(composer(page)).toHaveValue('')
  await expect(page.getByRole('button', { name: 'Tocar o áudio' })).toHaveCount(0)
})

test('a browser that refuses the microphone is explained in simple words', async ({ page }) => {
  await page.addInitScript(TALK.deny)
  await page.goto(VOICE)
  await mic(page).click()
  await expect(page.getByRole('alert')).toContainText('Libere o microfone nas permissões deste site')
  await press(page, 'Fechar')
  await expect(composer(page)).toBeVisible()
})

test('the answer to a spoken question can be listened to, paused and resumed', async ({ page }) => {
  await page.goto(VOICE)
  await answeredAloud(page)
  await press(page, 'Ouvir')
  await press(page, 'Pausar')
  await press(page, 'Continuar a ouvir')
  await expect(page.getByRole('button', { name: 'Pausar' })).toBeVisible()
})

test('any answer is listened to from the menu of the message', async ({ page }) => {
  await page.goto(VOICE)
  const answer = page.locator('article').filter({ has: page.getByRole('button', { name: 'Opções da mensagem' }) }).first()
  await answer.hover()
  await answer.getByRole('button', { name: 'Opções da mensagem' }).click()
  await press(page, 'Ouvir')
  await expect(page.getByRole('button', { name: 'Pausar' })).toBeVisible()
})

test('what is said on home begins a conversation', async ({ page }) => {
  await page.goto('/?scene=day&voice=on')
  await speak(page)
  await expect(page).toHaveURL(/#\/conversa\//)
  await expect(page.getByText(HEARD).first()).toBeVisible()
})
