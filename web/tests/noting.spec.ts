import AxeBuilder from '@axe-core/playwright'
import { expect, test, type Page } from '@playwright/test'
import { problemsOf } from './problems'
import { filled, listening, notingCard as card, takeNotes, TALK, VOICE } from './talking'

const REMINDER = 'Informe aos participantes que a reunião está sendo anotada.'

const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()
const mic = (page: Page) => page.getByRole('main').getByRole('button', { name: 'Falar' })

/** A conversation with one bot, which can be called. */
const CALLABLE = '/?scene=still&voice=on&call=listening#/conversa/presente'

/** The quiet conversation, with a microphone that hears as loud as said, and no screen chosen. */
async function open(page: Page, loud = 1, screen = TALK.noScreen, path = VOICE): Promise<void> {
  await page.addInitScript(TALK.hum, loud)
  await page.addInitScript(screen)
  await page.goto(path)
}

test('a meeting is noted, paused, finished, and its tasks go to the board only at a touch', async ({ page }) => {
  const problems = problemsOf(page)
  // After all that the demo says was said today: the record stands where the meeting was.
  await page.clock.setSystemTime(new Date('2026-12-22T23:00:00-03:00'))
  await open(page)
  await takeNotes(page)
  await expect(card(page)).toContainText(REMINDER)
  expect((await new AxeBuilder({ page }).include('main').analyze()).violations).toEqual([])
  // Never two at the microphone.
  await expect(mic(page)).toBeDisabled()
  await press(page, 'Pausar')
  await expect(card(page, 'Reunião em pausa')).toContainText(REMINDER)
  await expect(mic(page)).toBeEnabled()
  await press(page, 'Continuar')
  await expect(card(page)).toBeVisible()
  await press(page, 'Terminar e resumir')
  const record = page.getByRole('region', { name: /^Reunião anotada/ })
  await expect(record).toContainText('Combinamos o passeio de sábado')
  await expect(card(page)).toHaveCount(0)
  await record.getByRole('button', { name: 'Adicionar 1 ao Quadro' }).click()
  await expect(record).toContainText('no Quadro')
  expect(problems).toEqual([])
})

test('the sound of a tab or of the screen is heard with the microphone', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, 0, TALK.soundingScreen)
  await takeNotes(page)
  // The microphone is silent: what fills the meter is the screen.
  await expect(filled(page)).toBeVisible()
  expect(problems).toEqual([])
})

test('where the microphone is refused, nothing begins and it says so', async ({ page }) => {
  await page.addInitScript(TALK.deny)
  await page.addInitScript(TALK.noScreen)
  await page.goto(VOICE)
  await takeNotes(page)
  const failed = card(page, 'Anotar uma reunião')
  await expect(failed.getByRole('alert')).toContainText('não deixou usar o microfone')
  await failed.getByRole('button', { name: 'Fechar' }).click()
  await expect(failed).toHaveCount(0)
})

test('a microphone taken away in the middle pauses it, and it goes on at a touch', async ({ page }) => {
  await open(page)
  await page.addInitScript(() => {
    const asked = navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices)
    navigator.mediaDevices.getUserMedia = async (wanted) => {
      const stream = await asked(wanted)
      Object.assign(window, { heard: stream.getAudioTracks()[0] })
      return stream
    }
  })
  await page.reload()
  await takeNotes(page)
  await listening(page)
  await page.evaluate(() => (window as unknown as { heard: MediaStreamTrack }).heard.dispatchEvent(new Event('ended')))
  await expect(card(page, 'Reunião em pausa')).toContainText('O microfone parou.')
  await press(page, 'Continuar')
  await expect(card(page)).toBeVisible()
})

test('a microphone taken away before it begins to listen is told too', async ({ page }) => {
  await page.addInitScript(TALK.hum, 1)
  await page.addInitScript(TALK.noScreen)
  await page.addInitScript(() => {
    const asked = navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices)
    navigator.mediaDevices.getUserMedia = async (wanted) => {
      const stream = await asked(wanted)
      setTimeout(() => stream.getAudioTracks()[0]?.dispatchEvent(new Event('ended')))
      return stream
    }
  })
  await page.goto(VOICE)
  await takeNotes(page)
  await expect(card(page, 'Reunião em pausa')).toContainText('O microfone parou.')
})

test('it goes on while other pages are looked at, always with a sign', async ({ page }) => {
  await open(page)
  await takeNotes(page)
  await expect(card(page)).toBeVisible()
  await page.evaluate(() => (location.hash = '#/'))
  await expect(page.getByText('Ouvindo a reunião')).toBeVisible()
  await press(page, 'Pausar')
  await expect(page.getByText('Reunião em pausa')).toBeVisible()
  await page.getByRole('link', { name: 'Voltar à reunião' }).click()
  await expect(card(page, 'Reunião em pausa')).toBeVisible()
})

test('a call pauses it, and it cannot go on while the call does', async ({ page }) => {
  await open(page, 1, TALK.noScreen, CALLABLE)
  await takeNotes(page)
  await listening(page)
  await press(page, 'Ligar')
  await expect(page).toHaveURL(/ligacao/)
  await page.evaluate(() => (location.hash = '#/conversa/presente'))
  const paused = card(page, 'Reunião em pausa')
  await expect(paused.getByRole('button', { name: 'Continuar' })).toBeDisabled()
})

test('a meeting left on asks after a long silence, and pauses when nobody answers', async ({ page }) => {
  await page.clock.install()
  await open(page, 0)
  await takeNotes(page)
  await listening(page)
  await page.clock.fastForward('10:00')
  await expect(card(page)).toContainText('A reunião continua?')
  await press(page, 'Continuar')
  await expect(card(page)).not.toContainText('A reunião continua?')
  await page.clock.fastForward('10:00')
  await expect(card(page)).toContainText('A reunião continua?')
  await page.clock.fastForward('05:00')
  await expect(card(page, 'Reunião em pausa')).toContainText('silêncio prolongado')
})

test('two hours are counted, and it stops at the limit of hours', async ({ page }) => {
  await page.clock.install()
  await open(page)
  await takeNotes(page)
  await listening(page)
  await expect(filled(page)).toBeVisible()
  await page.clock.fastForward('02:00:00')
  await expect(card(page)).toContainText(/2:00:\d\d/)
  await page.clock.fastForward('02:00:00')
  const paused = card(page, 'Reunião em pausa')
  await expect(paused).toContainText('Limite de 4 horas')
  await expect(paused.getByRole('button', { name: 'Continuar' })).toBeDisabled()
})

test('with the voice off, it offers to turn it on', async ({ page }) => {
  await page.goto('/?scene=still&voice=off#/conversa/agenda')
  await takeNotes(page)
  await expect(page.getByRole('dialog', { name: 'Voz' })).toBeVisible()
})
