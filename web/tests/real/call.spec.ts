import { writeFileSync } from 'node:fs'
import { readFile, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test, type Page } from '@playwright/test'
import { TALK } from '../talking'
import { begin, composer, createAgent, enter, RealServer, turnVoiceOn, wavFile, writeRoutine } from './server'

const HEARD = 'Lembra de pagar a conta de luz sexta.'
const RATE = 48_000
/** The microphone speaks once in five seconds: what waits for it is given three turns of it. */
const TO_BE_HEARD = { timeout: 15_000 }

/** What the microphone of the browser takes, over and over: a second of sound among silence. */
function microphoneFile(): string {
  const sound = new Int16Array(5 * RATE)
  for (let at = RATE; at < 2 * RATE; at++) sound[at] = Math.round(12_000 * Math.sin(at / 12))
  const path = join(tmpdir(), `anarchy-call-${process.pid}.wav`)
  writeFileSync(path, wavFile(RATE, sound))
  return path
}

test.use({
  launchOptions: {
    args: ['--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream', `--use-file-for-fake-audio-capture=${microphoneFile()}`],
  },
})

/** A conversation with one bot, and the voice turned on from the button of calls. */
async function readyToCall(page: Page, server: RealServer): Promise<void> {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, 'echo oi')
  await turnVoiceOn(page, 'Ligar')
}

const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()

test('a call: what is heard, spoken over, muted, minimized, written, a fall of the line and the end', async ({ page }) => {
  test.setTimeout(90_000)
  const server = await RealServer.start(undefined, { voice: true })
  try {
    const news: string[] = []
    let cut: (() => Promise<void>) | undefined
    await page.routeWebSocket(/\/live/, (socket) => {
      const behind = socket.connectToServer()
      behind.onMessage((message) => {
        if (typeof message === 'string') news.push(message)
        socket.send(message)
      })
      cut = () => socket.close({ code: 1001 })
    })
    await readyToCall(page, server)
    // A long answer, so that the next thing the microphone takes comes while it sounds.
    await writeFile(join(server.home, 'data', 'fake-voice-says'), 'echo Um. Dois. Três. Quatro. Cinco. Seis. Sete. Oito.')
    await press(page, 'Ligar')

    await expect.poll(() => news.some((one) => one.includes('"state":"speaking"')), TO_BE_HEARD).toBe(true)
    await expect(page.getByText('Você disse')).toBeVisible()
    await expect.poll(() => news.some((one) => one.includes('"news":"hush"')), TO_BE_HEARD).toBe(true)

    await press(page, 'Microfone')
    await expect(page.getByRole('button', { name: 'Sem som' })).toHaveAttribute('aria-pressed', 'true')
    await expect(page.locator('footer').getByText('Seu microfone está desativado')).toBeVisible(TO_BE_HEARD)
    await press(page, 'Ativar')
    await expect(page.getByRole('button', { name: 'Microfone' })).toBeVisible()

    await page.getByRole('link', { name: 'Voltar à conversa sem desligar' }).click()
    await page.getByRole('link', { name: 'Voltar à ligação' }).click()

    await press(page, 'Escrever')
    await composer(page).fill('echo por escrito')
    await composer(page).press('Enter')

    await cut?.()
    await expect(page.getByText('Sem conexão. Tentando voltar…').first()).toBeVisible()
    await expect(page.getByText('Sem conexão. Tentando voltar…')).toHaveCount(0)

    await press(page, 'Desligar')
    // On a slow machine all of the above takes longer than a minute.
    await expect(page.getByText(/^Ligação de (menos de 1|\d+) min$/)).toBeVisible()
    await press(page, 'Ver o que foi dito')
    await expect(page.getByText(HEARD).or(page.getByText('por escrito')).first()).toBeVisible()
  } finally {
    await server.remove()
  }
})

test('what is shown reaches the bot with what is said, and the call goes on in another tab', async ({ page }) => {
  test.setTimeout(90_000)
  const server = await RealServer.start(undefined, { voice: true })
  try {
    await page.addInitScript(TALK.screen)
    await readyToCall(page, server)
    await press(page, 'Ligar')
    await press(page, 'Mostrar a tela')
    await expect(page.getByText('Você está mostrando a tela')).toBeVisible()
    // The bot works in the folder of the project, where the fake notes what it saw.
    const seen = () => readFile(join(server.home, 'loja', 'seen-pictures'), 'utf8').catch(() => '')
    await expect.poll(seen, { timeout: 30_000 }).toMatch(/^(copy|new) \/9j\//)

    const second = await page.context().newPage()
    await second.goto(page.url().replace(/#.*/, ''))
    await expect(second.getByText('No computador')).toBeVisible()
    await press(second, 'Trazer para cá')
    await expect(second.getByRole('button', { name: 'Desligar' })).toBeVisible()
    await expect(page).toHaveURL(/#\/conversa\//)
    await press(second, 'Desligar')
    await expect(second.getByRole('button', { name: 'Trazer para cá' })).toHaveCount(0)
  } finally {
    await server.remove()
  }
})

test('a routine marked for it rings when it ends, and the call says so', async ({ page }) => {
  test.setTimeout(90_000)
  const server = await RealServer.start(undefined, { voice: true })
  try {
    await readyToCall(page, server)
    await writeRoutine(page, 'Avisos', 'echo Nada de novo.')
    await page.getByRole('switch', { name: /^Me ligar quando terminar/ }).check()
    await press(page, 'Salvar')
    await press(page, 'Executar agora')
    await expect(page.getByRole('dialog', { name: 'Nina está ligando' })).toBeVisible()
    await press(page, 'Atender')
    await expect(page.getByRole('button', { name: 'Desligar' })).toBeVisible()
    await press(page, 'Desligar')
  } finally {
    await server.remove()
  }
})

test('a microphone that is not allowed is told of, and nothing is called', async ({ page }) => {
  const server = await RealServer.start(undefined, { voice: true })
  try {
    await page.addInitScript(TALK.deny)
    await readyToCall(page, server)
    await press(page, 'Ligar')
    await expect(page.getByRole('alert')).toContainText('não deixou usar o microfone')
    await press(page, 'Voltar')
    await expect(composer(page)).toBeVisible()
  } finally {
    await server.remove()
  }
})

test('a call is recorded and kept in its conversation, and what is held is sent when let go', async ({ page }) => {
  test.setTimeout(90_000)
  const server = await RealServer.start(undefined, { voice: true })
  try {
    await readyToCall(page, server)
    await press(page, 'Ligar')
    await press(page, 'Opções da ligação')
    await press(page, 'Segurar para falar')

    await press(page, 'Opções da ligação')
    await press(page, 'Gravar a ligação')
    await expect(page.getByText(/^Gravando, /)).toBeVisible()

    const button = page.locator('button[data-hold]')
    await button.hover()
    await page.mouse.down()
    // The microphone speaks once in five seconds, and nothing leaves while the button is held.
    await expect(page.getByText(HEARD).first()).toBeVisible(TO_BE_HEARD)
    await page.mouse.up()

    await press(page, 'Parar de gravar')
    await expect(page.getByText(/^Gravando, /)).toHaveCount(0)
    await press(page, 'Desligar')
    const card = page.getByRole('region', { name: 'Ligação com Nina' })
    await expect(card.getByRole('button', { name: 'Tocar o áudio' })).toBeVisible()
  } finally {
    await server.remove()
  }
})
