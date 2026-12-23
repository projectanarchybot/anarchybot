import { expect } from '@playwright/test'
import { go, say, test } from './server'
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
