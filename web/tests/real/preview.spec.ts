import { once } from 'node:events'
import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import { expect } from '@playwright/test'
import { openPanel } from '../conversationMenu'
import { problemsOf } from '../problems'
import { begin, createAgent, test, enter } from './server'

const APP = `<!doctype html><html lang="en"><title>shop</title><h1>Waiting</h1>
<script>document.querySelector('h1').textContent = 'Paying at ' + location.pathname</script></html>`

test('an app of this computer is shown from another origin', async ({ page, server }) => {
  const problems = problemsOf(page)
  const app = createServer((_, response) => response.writeHead(200, { 'Content-Type': 'text/html' }).end(APP))
  app.listen(0, '127.0.0.1')
  await once(app, 'listening')
  const { port } = app.address() as AddressInfo
  try {
    await enter(page, server)
    await createAgent(page, 'Nina')
    await begin(page, 'echo oi')
    await openPanel(page, 'Prévia do app')
    const address = page.getByRole('textbox', { name: 'Endereço do app' })
    await address.fill(`localhost:${port}/pay`)
    await address.press('Enter')

    const frame = page.locator('iframe')
    await expect(frame.contentFrame().getByRole('heading')).toHaveText('Paying at /pay')
    const shownFrom = new URL((await frame.getAttribute('src')) ?? '').origin
    expect(shownFrom).not.toBe(new URL(server.link).origin)
    expect(problems).toEqual([])
  } finally {
    app.closeAllConnections()
    app.close()
  }
})
