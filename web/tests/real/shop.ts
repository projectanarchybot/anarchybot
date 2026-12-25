import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdir } from 'node:fs/promises'
import { join } from 'node:path'
import { createInterface } from 'node:readline'
import { expect, type Page } from '@playwright/test'
import { begin, enter, go, press, type RealServer } from './server'
import { botCard } from '../arranged'

/** Serves the page from a program of its own, and says at which port: as text, which the tests do not colour. */
const SERVE = `require('node:http')
  .createServer((request, response) => {
    console.log(request.method)
    response.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' }).end(process.env.PAGE)
  })
  .listen(0, '127.0.0.1', function () { console.log(String(this.address().port)) })`

/**
 * Makes Nina, a bot with a browser, and has it open this page, which says `shown`. Then `use` goes
 * on with its address and with how many forms the page sent to it. One that `acts` does alone
 * whatever needs no yes at any level.
 */
export async function withShop(
  page: Page,
  server: RealServer,
  html: string,
  shown: string,
  use: (address: string, posted: () => number) => Promise<void>,
  { acts = false } = {},
): Promise<void> {
  // The program runs with a home of its own, and Chrome on Windows looks for these folders in a home.
  await Promise.all(['AppData/Local', 'AppData/Roaming'].map((folder) => mkdir(join(server.home, folder), { recursive: true })))
  // A bot reaches the pages of this computer that its project serves: the program works in its folder.
  const site = spawn(process.execPath, ['-e', SERVE], {
    cwd: join(server.home, 'loja'),
    env: { ...process.env, PAGE: html },
    stdio: ['ignore', 'pipe', 'inherit'],
  })
  const ended = once(site, 'exit')
  try {
    const lines = createInterface({ input: site.stdout })
    let posts = 0
    lines.on('line', (line) => (posts += line === 'POST' ? 1 : 0))
    const [port] = (await once(lines, 'line')) as [string]
    const address = `http://127.0.0.1:${port}`
    await enter(page, server)
    await go(page, '#/agentes/novo')
    await page.getByRole('textbox', { name: 'Nome' }).fill('Nina')
    await page.getByRole('switch', { name: /^Navegador próprio/ }).check()
    if (acts) await page.getByRole('radio', { name: 'Age', exact: true }).check()
    await press(page, 'Salvar')
    await expect(botCard(page, 'Nina')).toHaveAttribute('aria-current', 'page')

    await begin(page, `tool browser_open {"url":"${address}/"}`)
    if (!acts) await press(page, 'Autorizar')
    // The first use also starts the browser of the bot, which a busy machine of Windows takes long to do.
    await expect(page.locator('article').last()).toContainText(shown, { timeout: 30_000 })

    await use(address, () => posts)
  } finally {
    site.kill()
    await ended
  }
}
