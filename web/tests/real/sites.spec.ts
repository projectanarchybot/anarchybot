import { expect } from '@playwright/test'
import { go, press, say, test } from './server'
import { withShop } from './shop'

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

test('a password written in the request reaches the page and nothing else', async ({ page, server }) => {
  await withShop(page, server, PAGE, 'esperando', async (address) => {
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
  await withShop(page, server, BUTTON, 'esperando', async () => {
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
