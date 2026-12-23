import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdir } from 'node:fs/promises'
import { join } from 'node:path'
import { createInterface } from 'node:readline'
import { expect, type Page } from '@playwright/test'
import { begin, enter, go, press, say, test, type RealServer } from './server'

const PAGE = `<!doctype html><html lang="pt-BR"><title>Entrar</title>
<form method="post">
<label>Usuário <input name="user" autocomplete="username"></label>
<label>Senha <input type="password" name="pass"></label>
<button>Entrar</button>
</form>
<p id="state">esperando</p>
<script>
const form = document.forms[0]
form.addEventListener('submit', (event) => {
  event.preventDefault()
  state.textContent = 'entrou ' + form.user.value + ' com ' + form.pass.value
})
</script></html>`

const PASSWORD = 'senha "com" aspas'

/** A button that takes the corner of the page, so that where to press it is known. */
const BUTTON = `<!doctype html><html lang="pt-BR"><title>Pedidos</title><body style="margin:0">
<button style="width:200px;height:100px" onclick="this.textContent='apertado'">Apertar</button>
<p>esperando</p></html>`

/** Serves the page from a program of its own, and says at which port: as text, which the tests do not colour. */
const SERVE = `require('node:http')
  .createServer((_, response) => response.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' }).end(process.env.PAGE))
  .listen(0, '127.0.0.1', function () { console.log(String(this.address().port)) })`

/**
 * A bot with a browser, which opened `html`: served from a program of its own while `then` runs.
 * The page says `esperando`.
 */
async function opened(page: Page, server: RealServer, html: string, then: (address: string) => Promise<void>): Promise<void> {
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
    const [port] = (await once(createInterface({ input: site.stdout }), 'line')) as [string]
    const address = `http://127.0.0.1:${port}`
    await enter(page, server)
    await go(page, '#/agentes/novo')
    await page.getByRole('textbox', { name: 'Nome' }).fill('Nina')
    await page.getByRole('switch', { name: /^Navegador próprio/ }).check()
    await press(page, 'Salvar')
    await expect(page.getByRole('link', { name: 'Nina' })).toHaveAttribute('aria-current', 'page')

    await begin(page, `tool browser_open {"url":"${address}/"}`)
    await press(page, 'Autorizar')
    // The first use also starts the browser of the bot, which a busy machine of Windows takes long to do.
    await expect(page.locator('article').last()).toContainText('esperando', { timeout: 30_000 })
    await then(address)
  } finally {
    site.kill()
    await ended
  }
}

test('a password written in the request reaches the page and nothing else', async ({ page, server }) => {
  await opened(page, server, PAGE, async (address) => {
    await say(page, 'tool site_sign_in {}')
    const asking = page.getByRole('region', { name: `Entrar em ${address}` })
    await asking.getByLabel('Nome de usuário ou e-mail').fill('marina')
    await asking.getByLabel('Senha', { exact: true }).fill(PASSWORD)
    await asking.getByRole('button', { name: 'Entrar' }).click()

    await expect(page.locator('article').last()).toContainText('entrou marina')
    await expect(page.locator('body')).not.toContainText('com" aspas')

    await go(page, '#/configuracoes/senhas')
    await expect(page.getByRole('region', { name: 'Senhas dos sites' })).toContainText('marina, usada por Nina')
  })
})

for (let round = 0; round < 8; round++) test(`what the person shows in the browser is repeated by the bot ${round}`, async ({ page, server }) => {
  await opened(page, server, BUTTON, async () => {
    await press(page, 'Mais opções')
    await press(page, 'Navegador')
    await press(page, 'Ensinar mostrando')
    const card = page.getByRole('region', { name: 'Mostre para Nina' })
    await expect(card).toBeVisible()
    await page.locator('canvas').click({ position: { x: 100, y: 50 } })
    await expect(card).toContainText('Clicou em “Apertar”')
    await card.getByRole('button', { name: 'Terminei' }).click()
    await page.getByRole('dialog').getByRole('textbox').fill('Rotina da manhã')
    await page.getByRole('dialog').getByRole('button', { name: 'Salvar' }).click()
    await press(page, 'Devolver')

    await press(page, 'Repetir Rotina da manhã')
    // Only what the bot does is listed: the press shows there once it is repeated.
    const pressed = page.getByRole('listitem').filter({ hasText: 'Apertar' })
    const yes = page.getByRole('button', { name: 'Pode', exact: true })
    await expect(yes.or(pressed).first()).toBeVisible({ timeout: 30_000 })
    if (await yes.isVisible()) await yes.click()
    await expect(pressed).toBeVisible({ timeout: 30_000 })
  })
})
