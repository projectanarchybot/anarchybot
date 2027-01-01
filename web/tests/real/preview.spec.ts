import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { join } from 'node:path'
import { expect } from '@playwright/test'
import { openPanel } from '../conversationMenu'
import { problemsOf } from '../problems'
import { begin, createAgent, press, test, enter } from './server'

const APP = `<!doctype html><html lang="en"><title>shop</title><h1>Waiting</h1>
<script>document.querySelector('h1').textContent = 'Paying at ' + location.pathname</script></html>`
/** An app listening on a port the system picks. */
const PROGRAM = `require('node:http')
  .createServer((_, response) => response.writeHead(200, { 'Content-Type': 'text/html' }).end(${JSON.stringify(APP)}))
  .listen(0, '127.0.0.1', () => console.log('ready'))`

// Catches an app of the project that is not found, and one shown from where the session is.
test('an app of the project is found by its name and shown from another origin', async ({ page, server }) => {
  const problems = problemsOf(page)
  // Only what works in the folder of the project is listed.
  const app = spawn(process.execPath, ['-e', PROGRAM], { cwd: join(server.home, 'loja'), stdio: ['ignore', 'pipe', 'inherit'] })
  try {
    await once(app.stdout, 'data')
    await enter(page, server)
    await createAgent(page, 'Nina')
    await begin(page, 'echo oi')
    await openPanel(page, 'Prévia do app')
    await press(page, 'shop')

    const frame = page.locator('iframe')
    await expect(frame.contentFrame().getByRole('heading')).toHaveText('Paying at /')
    const shownFrom = new URL((await frame.getAttribute('src')) ?? '').origin
    expect(shownFrom).not.toBe(new URL(server.link).origin)
    expect(problems).toEqual([])
  } finally {
    const ended = once(app, 'exit')
    app.kill()
    await ended
  }
})
