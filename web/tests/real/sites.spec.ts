import { once } from 'node:events'
import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import { expect } from '@playwright/test'
import { begin, enter, go, press, say, test } from './server'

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

test('a password written in the request reaches the page and nothing else', async ({ page, server }) => {
  const site = createServer((_, response) => response.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' }).end(PAGE))
  site.listen(0, '127.0.0.1')
  await once(site, 'listening')
  const address = `http://127.0.0.1:${(site.address() as AddressInfo).port}`
  try {
    await enter(page, server)
    await go(page, '#/agentes/novo')
    await page.getByRole('textbox', { name: 'Nome' }).fill('Nina')
    await page.getByRole('switch', { name: /^Navegador próprio/ }).check()
    await press(page, 'Salvar')
    await expect(page.getByRole('link', { name: 'Nina' })).toHaveAttribute('aria-current', 'page')

    await begin(page, `tool browser_open {"url":"${address}/"}`)
    await press(page, 'Autorizar')
    await expect(page.locator('article').last()).toContainText('esperando')

    await say(page, 'tool site_sign_in {}')
    const asking = page.getByRole('region', { name: `Entrar em ${address}` })
    await asking.getByLabel('Nome de usuário ou e-mail').fill('marina')
    await asking.getByLabel('Senha', { exact: true }).fill(PASSWORD)
    await asking.getByRole('button', { name: 'Entrar' }).click()

    await expect(page.locator('article').last()).toContainText('entrou marina')
    await expect(page.locator('body')).not.toContainText('com" aspas')

    await go(page, '#/configuracoes/senhas')
    await expect(page.getByRole('region', { name: 'Senhas dos sites' })).toContainText('marina, usada por Nina')
  } finally {
    site.closeAllConnections()
    site.close()
  }
})
