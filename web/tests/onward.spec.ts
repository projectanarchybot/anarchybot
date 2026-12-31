import { expect, test, type Page } from '@playwright/test'
import { Server, showCart } from './imitated'
import { dialog, press } from './named'

const TICK = 'Mandar também a resposta do bot para quem faz o anarchy'
const HERE = 'Quem cuida deste servidor recebe a resposta, o motivo e o seu nome.'

/** Opens the window that reports the answer on screen, told whether it also goes to who makes anarchy. */
async function reporting(page: Page, onward: boolean): Promise<Server> {
  const server = await Server.on(page)
  // Straight to the conversation: a phone shows the list over it otherwise.
  await page.goto('/#/conversa/c1')
  await server.welcome()
  await showCart(server, page)
  await page.locator('article').filter({ hasText: 'Mensagem antiga.' }).hover()
  await page.getByRole('button', { name: 'Opções da mensagem' }).click()
  await press(page, 'Denunciar resposta')
  await server.reply('reportsOnward', { reportsOnward: onward })
  return server
}

const reported = { type: 'reportAnswer', request: expect.any(Number), conversationId: 'c1', messageId: 'old', reason: 'offensive', note: '' }

test('with nowhere to send on, the window says only who takes care of the server', async ({ page }) => {
  const server = await reporting(page, false)
  const window = dialog(page, 'Denunciar resposta')

  await expect(window.getByText(`${HERE} Só sai do servidor se essa pessoa enviar.`)).toBeVisible()
  await expect(window.getByRole('switch')).toHaveCount(0)
  await press(page, 'Denunciar')

  expect(await server.reply('reportAnswer')).toEqual({ ...reported, answer: false })
})

for (const sends of [false, true]) {
  test(`the answer of the bot goes to who makes anarchy only with the switch ${sends ? 'on' : 'off'}`, async ({ page }) => {
    const server = await reporting(page, true)
    const window = dialog(page, 'Denunciar resposta')

    await expect(window.getByText(`${HERE} Quem faz o anarchy recebe só o motivo e o que você escrever, sem o seu nome.`)).toBeVisible()
    const tick = window.getByRole('switch', { name: TICK })
    await expect(tick).not.toBeChecked()
    if (sends) await tick.check()
    await press(page, 'Denunciar')

    expect(await server.reply('reportAnswer')).toEqual({ ...reported, answer: sends })
    await expect(window.getByRole('status')).toHaveText('Denúncia enviada.')
  })
}

// Pictures of the window, to be looked at.
for (const theme of ['light', 'dark'] as const) {
  for (const [width, height] of [[1280, 800], [320, 640]] as const) {
    for (const onward of [false, true]) {
      test(`the window of a report, ${onward ? 'sent on' : 'kept here'}, ${width}, ${theme}`, async ({ page }) => {
        await page.emulateMedia({ colorScheme: theme, reducedMotion: 'reduce' })
        // Before it is opened: a change of width draws the conversation anew, with no window.
        await page.setViewportSize({ width, height })
        await reporting(page, onward)
        const window = dialog(page, 'Denunciar resposta')
        await expect(window).toBeVisible()
        await expect(window.getByRole('switch')).toHaveCount(onward ? 1 : 0)
        await page.screenshot({ path: `shots/denuncia-${onward ? 'adiante' : 'aqui'}-${width}-${theme}.png` })
      })
    }
  }
}
