import { expect, test } from '@playwright/test'
import { notingCard as card, takeNotes } from '../talking'
import { begin, createAgent, enter, RealServer, turnVoiceOn } from './server'

test('a meeting is noted over a network that falls, with the page closed and opened again', async ({ page }) => {
  const server = await RealServer.start(undefined, { voice: true })
  try {
    await enter(page, server)
    await createAgent(page, 'Nina')
    await begin(page, 'echo oi')
    await turnVoiceOn(page, 'Falar')

    let down = true
    await page.route('**/noting/**', (route) => (down ? route.abort() : route.continue()))
    await takeNotes(page)
    await expect(card(page)).toContainText(/0:0[1-9]/)
    const tried = page.waitForRequest('**/noting/**')
    await page.getByRole('button', { name: 'Pausar', exact: true }).click()
    // By now the piece is on the device, where it stays while nothing takes it.
    await tried
    await page.reload()
    await expect(card(page, 'Reunião em pausa')).toBeVisible()
    await page.getByRole('button', { name: 'Terminar e resumir' }).click()
    await expect(card(page, 'Resumindo a reunião')).toContainText('Escutando o que falta')
    down = false
    const record = page.getByRole('region', { name: /^Reunião anotada/ })
    await expect(record).toContainText('Combinaram o passeio de sábado.', { timeout: 40_000 })
    await record.getByRole('button', { name: 'Pôr 1 no Quadro' }).click()
    await expect(record).toContainText('no Quadro')
    await page.reload()
    await expect(record).toContainText('Sair às 8')
  } finally {
    await server.remove()
  }
})
