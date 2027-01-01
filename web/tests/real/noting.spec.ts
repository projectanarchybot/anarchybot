import { expect, test } from '@playwright/test'
import { notingCard as card, takeNotes } from '../talking'
import { RealServer, talkingTo } from './server'

test('a meeting is noted over a network that falls, with the page closed and opened again', async ({ page }) => {
  const server = await RealServer.start(undefined, { voice: true })
  try {
    await talkingTo(page, server)

    let down = true
    await page.route('**/noting/**', (route) => (down ? route.abort() : route.continue()))
    await takeNotes(page)
    await expect(card(page)).toContainText(/0:0[1-9]/)
    const tried = page.waitForRequest('**/noting/**')
    await page.getByRole('button', { name: 'Pausar', exact: true }).click()
    // By now the piece is on the device, where it stays while nothing takes it. It goes light, and
    // the server takes it so: the record below is of what it heard.
    expect((await tried).headers()['content-type']).toBe('audio/ogg')
    await page.reload()
    await expect(card(page, 'Reunião em pausa')).toBeVisible()
    await page.getByRole('button', { name: 'Terminar e resumir' }).click()
    await expect(card(page, 'Resumindo a reunião')).toContainText('Transcrevendo o restante')
    down = false
    const record = page.getByRole('region', { name: /^Reunião anotada/ })
    await expect(record).toContainText('Combinaram o passeio de sábado.', { timeout: 40_000 })
    await record.getByRole('button', { name: 'Adicionar 1 ao Quadro' }).click()
    await expect(record).toContainText('no Quadro')
    await page.reload()
    await expect(record).toContainText('Sair às 8')
  } finally {
    await server.remove()
  }
})

test('a browser that cannot make Opus sends what it always did', async ({ page }) => {
  const server = await RealServer.start(undefined, { voice: true })
  try {
    await page.addInitScript(() => Object.assign(window, { AudioEncoder: undefined }))
    await talkingTo(page, server)
    await takeNotes(page)
    await expect(card(page)).toContainText(/0:0[1-9]/)
    const sent = page.waitForRequest('**/noting/**')
    await page.getByRole('button', { name: 'Pausar', exact: true }).click()
    expect((await sent).headers()['content-type']).toBe('audio/wav')
  } finally {
    await server.remove()
  }
})
