import { expect, test, type Page } from '@playwright/test'
import { tryOwnTool } from './ownTool'
import { card, dialog } from './regions'


async function openSettings(page: Page, path = '') {
  await page.goto(`/?scene=still#/configuracoes${path}`)
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
}

test('accounts show their way in, and a key can be set and removed', async ({ page }) => {
  await openSettings(page)
  const accounts = card(page, 'Contas')
  await expect(accounts).toContainText('Entrou com a conta')
  await expect(accounts).toContainText('Chave de API com final 4f2a')

  await accounts.getByRole('button', { name: /^Claude Code/ }).first().click()
  const form = dialog(page, 'Conta')
  const field = form.getByLabel('Chave de API, no lugar do login')
  await expect(field).toHaveAttribute('type', 'password')
  await field.fill('sk-test-wxyz')
  await page.keyboard.press('Enter')
  await expect(form).toHaveCount(0)
  await expect(accounts).toContainText('Chave de API com final wxyz')

  // Saved, it goes by the name the dialog gave it.
  await accounts.getByRole('button', { name: /^Claude, Principal/ }).click()
  await expect(field).toHaveValue('')
  await form.getByRole('button', { name: 'Remover chave' }).click()
  await dialog(page, 'Remover a chave?').getByRole('button', { name: 'Remover chave' }).click()
  await page.keyboard.press('Escape')
  await expect(form).toHaveCount(0)
  await expect(accounts).toContainText('Falta entrar')
  await accounts.getByRole('button', { name: 'Conectar Claude Code' }).click()
  await expect(accounts).toContainText('Entrou com a conta')
})

test('another account is signed in from here, put in use and removed', async ({ page }) => {
  await openSettings(page)
  const accounts = card(page, 'Contas')
  await expect(accounts.getByRole('switch', { name: 'Trocar de conta sozinho' })).not.toBeChecked()
  await accounts.getByRole('switch', { name: 'Esperar o limite voltar' }).check()
  await expect(accounts.getByRole('switch', { name: 'Esperar o limite voltar' })).toBeChecked()

  await accounts.getByRole('button', { name: 'Adicionar conta' }).click()
  await dialog(page, 'Adicionar conta').getByRole('textbox', { name: 'Nome' }).fill('Pessoal')
  await dialog(page, 'Adicionar conta').getByRole('button', { name: 'Salvar' }).click()
  const form = dialog(page, 'Conta')
  await expect(form.getByRole('button', { name: 'Entrar', exact: true })).toBeVisible()
  await form.getByRole('button', { name: 'Usar esta conta: Claude Code' }).click()
  await expect(form.getByRole('button', { name: 'Usar esta conta: Claude Code' })).toHaveCount(0)
  await form.getByRole('button', { name: 'Remover conta' }).click()
  await dialog(page, 'Remover Pessoal?').getByRole('button', { name: 'Remover conta' }).click()
  await expect(accounts).not.toContainText('Pessoal')
})

test('a service of models is tried, saved and removed', async ({ page }) => {
  await openSettings(page)
  const services = card(page, 'Outros modelos')
  await services.getByRole('button', { name: 'Novo serviço' }).click()
  const form = dialog(page, 'Novo serviço')
  await form.getByRole('textbox', { name: 'Nome' }).fill('Meu servidor')
  await form.getByRole('textbox', { name: 'Endereço' }).fill('http://localhost:9')
  await form.getByRole('button', { name: 'Testar' }).click()
  await expect(form.getByRole('status')).toHaveText('O endereço não respondeu.')
  await form.getByRole('textbox', { name: 'Endereço' }).fill('http://localhost:8000/v1')
  await form.getByRole('button', { name: 'Testar' }).click()
  await expect(form.getByRole('status')).toHaveText('Funciona: 2 modelos')
  await form.getByRole('button', { name: 'Salvar' }).click()
  await expect(form).toHaveCount(0)

  await services.getByRole('button', { name: /^Meu servidor/ }).click()
  await dialog(page, 'Serviço').getByRole('button', { name: 'Remover serviço' }).click()
  await dialog(page, 'Remover Meu servidor?').getByRole('button', { name: 'Remover serviço' }).click()
  await expect(services).not.toContainText('Meu servidor')
})

test('the limit of everyone can be changed and taken away', async ({ page }) => {
  await openSettings(page)
  const limit = card(page, 'Limite de todos')
  await limit.getByRole('button', { name: 'Mudar limite' }).click()
  const field = page.getByRole('spinbutton', { name: 'Limite do mês, em US$' })
  await expect(field).toBeFocused()
  await field.fill('80')
  await page.keyboard.press('Enter')
  await expect(limit).toContainText(/de US\$\s80/)
  await limit.getByRole('button', { name: 'Mudar limite' }).click()
  await field.fill('')
  await page.keyboard.press('Enter')
  await expect(limit).toContainText('Sem limite')
})

test('connectors are added, switched, told when wrong and removed', async ({ page }) => {
  await openSettings(page)
  // They are kept in the store, where the settings lead.
  await page.getByRole('main').getByRole('link', { name: /^Conectores/ }).click()
  const connectors = card(page, 'Adicionados por você')
  await expect(connectors).toContainText('14 ferramentas')
  await expect(connectors).toContainText('Entrar de novo')
  await connectors.getByRole('switch', { name: 'Ligar GitHub' }).uncheck()
  await expect(connectors.getByRole('switch', { name: 'Ligar GitHub' })).not.toBeChecked()

  await page.getByRole('button', { name: 'Adicionar o seu' }).click()
  const form = dialog(page, 'Adicionar o seu')
  await form.getByRole('textbox', { name: 'Nome' }).fill('Docs')
  await form.getByRole('textbox', { name: 'Endereço' }).fill('http://localhost:9')
  await form.getByRole('button', { name: 'Salvar' }).click()
  await expect(form.getByRole('alert')).toHaveText('O endereço não respondeu.')
  await form.getByRole('textbox', { name: 'Endereço' }).fill('http://localhost:4100')
  await form.getByRole('button', { name: 'Salvar' }).click()
  await expect(form).toHaveCount(0)

  await connectors.getByRole('button', { name: /^Docs/ }).click()
  await dialog(page, 'Conector').getByRole('textbox', { name: 'Endereço' }).fill('https://mcp.example.com/refused')
  await dialog(page, 'Conector').getByRole('button', { name: 'Salvar' }).click()
  await expect(connectors).toContainText('Recusou o acesso')

  await connectors.getByRole('button', { name: /^Docs/ }).click()
  await dialog(page, 'Conector').getByRole('button', { name: 'Remover conector' }).click()
  await dialog(page, 'Remover Docs?').getByRole('button', { name: 'Remover conector' }).click()
  await expect(connectors).not.toContainText('Docs')
})

test('a connector is signed in to in another tab, or with the address it stopped at, and left', async ({ page }) => {
  await openSettings(page, '/conectores')
  const connectors = card(page, 'Adicionados por você')
  await connectors.getByRole('button', { name: 'Entrar: Agenda' }).click()
  const form = dialog(page, 'Entrar em Agenda')
  await expect(form).toContainText('contas.example.com')
  const opened = page.waitForEvent('popup')
  await form.getByRole('button', { name: 'Abrir' }).click()
  await (await opened).close()

  const stopped = form.getByRole('textbox', { name: /Cole o endereço/ })
  await stopped.fill('http://127.0.0.1:4317/elsewhere')
  await form.getByRole('button', { name: 'Concluir' }).click()
  await expect(form.getByRole('alert')).toBeVisible()
  await stopped.fill('http://127.0.0.1:4317/oauth/return?code=1&state=2')
  await form.getByRole('button', { name: 'Concluir' }).click()
  await expect(form).toHaveCount(0)
  await expect(connectors.getByRole('switch', { name: 'Ligar Agenda' })).toBeChecked()

  await connectors.getByRole('button', { name: /^Agenda/ }).click()
  await dialog(page, 'Conector').getByRole('button', { name: 'Sair da conta' }).click()
  await dialog(page, 'Sair de Agenda?').getByRole('button', { name: 'Sair da conta' }).click()
  await expect(connectors).toContainText('Precisa entrar')
})

test('a server that registers nobody asks for the id of an app', async ({ page }) => {
  await openSettings(page, '/conectores')
  const connectors = card(page, 'Adicionados por você')
  await page.getByRole('button', { name: 'Adicionar o seu' }).click()
  const added = dialog(page, 'Adicionar o seu')
  await added.getByRole('textbox', { name: 'Nome' }).fill('Docs')
  await added.getByRole('textbox', { name: 'Endereço' }).fill('https://mcp.example.com/typed')
  await added.getByRole('button', { name: 'Salvar' }).click()

  await connectors.getByRole('button', { name: 'Entrar: Docs' }).click()
  const form = dialog(page, 'Entrar em Docs')
  await expect(form).toContainText('/oauth/return')
  await form.getByRole('textbox', { name: 'Identificador do aplicativo' }).fill('meu-app')
  await form.getByRole('button', { name: 'Salvar' }).click()
  await expect(form).toContainText('contas.example.com')
})

test('a key in the vault is kept, given to agents and deleted, and never shown', async ({ page }) => {
  await openSettings(page)
  const vault = card(page, 'Cofre')
  await vault.getByRole('button', { name: 'Guardar chave' }).click()
  const form = dialog(page, 'Guardar chave')
  await form.getByRole('textbox', { name: 'Nome' }).fill('Token de teste')
  await form.getByLabel('Valor').fill('segredo-1234')
  await form.getByRole('checkbox', { name: 'Ivo' }).check()
  await form.getByRole('button', { name: 'Salvar' }).click()
  await expect(vault).toContainText('Em uso por Ivo')
  await expect(vault).toContainText('•••• 1234')
  await expect(page.getByText('segredo-1234')).toHaveCount(0)

  await vault.getByRole('button', { name: /^Token de teste/ }).click()
  await expect(dialog(page, 'Chave guardada').getByLabel('Novo valor')).toHaveValue('')
  await dialog(page, 'Chave guardada').getByRole('button', { name: 'Apagar chave' }).click()
  await dialog(page, 'Apagar Token de teste?').getByRole('button', { name: 'Apagar chave' }).click()
  await expect(vault).not.toContainText('Token de teste')
})

test('a backup can be made now, and restoring one opens the copies', async ({ page }) => {
  await openSettings(page)
  const backup = card(page, 'Backup')
  await expect(backup).toContainText('14 dias seguidos com cópia')
  await backup.getByRole('button', { name: 'Fazer agora' }).click()
  await backup.getByRole('button', { name: 'Restaurar' }).click()
  const copies = dialog(page, 'Voltar a uma cópia')
  await expect(copies.getByRole('radio', { name: /Um arquivo meu/ })).toBeVisible()
  await expect(backup).not.toContainText('anarchy-bot')
})

test('another browser can be ended and the code changed, both after asking', async ({ page }) => {
  await openSettings(page)
  const access = card(page, 'Acesso')
  await expect(access).toContainText('Você')
  await access.getByRole('button', { name: 'Encerrar' }).click()
  await dialog(page, 'Encerrar Celular?').getByRole('button', { name: 'Encerrar' }).click()
  await expect(access).not.toContainText('Celular')
  await access.getByRole('button', { name: 'Trocar o código' }).click()
  await dialog(page, 'Trocar o código?').getByRole('button', { name: 'Trocar o código' }).click()
  await expect(access).toContainText('482913')
})

test('theme and language are kept by the browser, the theme already at the first paint', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' })
  await openSettings(page)
  await page.getByRole('radio', { name: 'Escuro' }).check()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  // Set before the app runs: the script of the page alone is enough.
  await page.route('**/assets/*.js', (route) => route.abort())
  await page.reload()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await expect(page.locator('meta[name="theme-color"][media="all"]')).toHaveAttribute('data-scheme', 'dark')
  await page.unroute('**/assets/*.js')
  await page.reload()

  await page.getByRole('combobox', { name: 'Idioma' }).selectOption('en')
  await expect(page.getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible()
  await page.getByRole('radio', { name: 'System' }).check()
  await expect(page.locator('html')).not.toHaveAttribute('data-theme')
})

test('the notices of a conversation lead to the right place', async ({ page }) => {
  await page.goto('/?scene=states#/conversas')
  await page.getByRole('button', { name: 'Conectar' }).click()
  await expect(card(page, 'Contas')).toBeFocused()
  await page.goBack()
  await page.getByRole('button', { name: 'Aumentar' }).click()
  await expect(page.getByRole('textbox', { name: 'Nome' })).toHaveValue('Nina')
})

test('on the phone, a list of groups and one screen for each', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await openSettings(page)
  await expect(page.getByRole('link', { name: /Contas.*Claude Code e Codex conectados/s })).toBeVisible()
  await expect(page.getByRole('heading', { level: 2, name: 'Tema' })).not.toHaveClass(/sr-only/)
  await page.getByRole('link', { name: /Cofre.*2 chaves guardadas/s }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Cofre' })).toBeVisible()
  await expect(page.getByRole('button', { name: /Chave do Pix de teste/ })).toBeVisible()
  await page.getByRole('link', { name: 'Voltar' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Configurações' })).toBeVisible()
})

/** Disconnects the bot the demo comes with, and returns its dialog, left open. */
async function disconnectTelegram(page: Page) {
  await card(page, 'Onde avisar').getByRole('button', { name: /^Telegram/ }).click()
  const form = dialog(page, 'Telegram')
  await form.getByRole('button', { name: 'Desconectar' }).click()
  await dialog(page, 'Desconectar o Telegram?').getByRole('button', { name: 'Desconectar' }).click()
  return form
}

test('notices are chosen for each way, and Telegram is connected by a code', async ({ page }) => {
  await openSettings(page)
  const notices = card(page, 'Avisos')
  const answers = notices.getByRole('switch', { name: 'Resposta pronta' })
  await answers.uncheck()
  await expect(answers).not.toBeChecked()
  await notices.getByRole('radio', { name: 'Telegram' }).check()
  await expect(answers).toBeChecked()
  const text = notices.getByRole('switch', { name: 'Mostrar o começo' })
  await expect(text).not.toBeChecked()
  await text.check()
  await expect(text).toBeChecked()

  const places = card(page, 'Onde avisar')
  await expect(places).toContainText('Conversa com @seu_time_bot')
  const form = await disconnectTelegram(page)
  const token = form.getByLabel('Token do bot')
  await expect(token).toHaveAttribute('type', 'password')
  await expect(form).toContainText('aparece no Telegram')
  await token.fill('123456:test-token')
  await page.keyboard.press('Enter')
  await expect(form).toContainText('K7QM4XWP')
  await expect(token).toHaveCount(0)
  // The same code, drawn for the camera of a phone.
  await expect(form.getByRole('img', { name: 'Desenho que abre a conversa no Telegram' })).toBeVisible()
  await expect(form.getByRole('link', { name: 'Abrir no Telegram' })).toHaveAttribute('href', 'https://t.me/seu_time_bot?start=K7QM4XWP')
  await form.getByRole('button', { name: 'Fechar' }).last().click()
  await expect(places).toContainText('Falta mandar o código')
  await expect(notices.getByRole('radio', { name: 'Telegram' })).toBeVisible()
})

test('the owner links a number of WhatsApp, which then has notices of its own', async ({ page }) => {
  await openSettings(page)
  const notices = card(page, 'Avisos')
  await expect(notices.getByRole('radio', { name: 'WhatsApp' })).toHaveCount(0)
  const places = card(page, 'Onde avisar')
  await places.getByRole('button', { name: /^WhatsApp/ }).click()
  const form = dialog(page, 'WhatsApp')
  await form.getByLabel('Identificação do número').fill('100000000000001')
  await form.getByLabel('Chave de acesso').fill('test-key')
  await form.getByLabel('Chave secreta do aplicativo').fill('test-secret')
  await page.keyboard.press('Enter')
  await expect(form).toContainText('H3NP8RTA')
  await expect(form).toContainText('https://time.example.com/whatsapp')
  await expect(form).toContainText('bot_request')
  await form.getByRole('button', { name: 'Fechar' }).last().click()
  await expect(places).toContainText('Falta mandar o código')
  // The card holds two ways: WhatsApp takes the second one only when Telegram leaves it.
  await expect(notices.getByRole('radio', { name: 'WhatsApp' })).toHaveCount(0)
  const telegram = await disconnectTelegram(page)
  await telegram.getByRole('button', { name: 'Fechar' }).first().click()
  await expect(notices.getByRole('radio', { name: 'WhatsApp' })).toBeVisible()
})

test('what goes to another place is told before it is downloaded', async ({ page }) => {
  await openSettings(page)
  await card(page, 'Backup').getByRole('button', { name: 'Baixar tudo para mudar de lugar' }).click()
  const move = dialog(page, 'Mudar de lugar')
  await expect(move).toContainText('1.240 arquivos, até 86,4 MB antes de comprimir')
  await expect(move).toContainText('é a sua pasta pessoal inteira')
  await expect(move).toContainText('Chaves do cofre: GITHUB_TOKEN')
  await expect(move).toContainText('Campos guardados com o cofre, em: Passaporte')
  // On the computer itself nothing is asked to prove who it is.
  await expect(move.getByRole('textbox')).toHaveCount(0)
  await move.getByRole('button', { name: 'Baixar' }).click()
  await expect(move).toHaveCount(0)
})

async function addTool(page: Page) {
  await card(page, 'Outras ferramentas').getByRole('button', { name: 'Pôr outra ferramenta' }).click()
  return dialog(page, 'Pôr outra ferramenta')
}

test('a tool of the list is installed only after a yes, and is signed in to on its page', async ({ page }) => {
  await openSettings(page)
  const tools = card(page, 'Outras ferramentas')
  await expect(tools).toContainText('Versão nova: 0.12')

  const picker = await addTool(page)
  await expect(picker).toContainText('Falta o Node')
  await picker.getByRole('button', { name: 'Instalar' }).first().click()
  const consent = dialog(page, 'Instalar o Kimi Code?')
  await expect(consent).toContainText('De code.kimi.com')
  await consent.getByRole('button', { name: 'Instalar' }).click()

  const installing = dialog(page, 'Instalando o Kimi Code')
  await installing.getByRole('button', { name: 'Entrar' }).click()
  const entering = dialog(page, 'Entrar no Kimi Code')
  await expect(entering).toContainText('WXYZ-9K2Q')
  await expect(entering.getByRole('link', { name: 'Abrir kimi.com' })).toBeVisible()
  // The made-up person enters on the page, and both windows close by themselves.
  await expect(entering).toHaveCount(0)
  await expect(installing).toHaveCount(0)
  await expect(tools).toContainText('Kimi Code')
})

test('a tool of the person is tried, saved and removed', async ({ page }) => {
  await openSettings(page)
  const tools = card(page, 'Outras ferramentas')

  const own = await tryOwnTool(page, 'Assistente da loja', '/opt/loja/assistente --acp')
  await own.getByRole('button', { name: 'Salvar' }).click()
  await expect(own).toHaveCount(0)

  await tools.getByRole('button', { name: /^Assistente da loja/ }).click()
  await own.getByRole('button', { name: 'Remover ferramenta' }).click()
  await dialog(page, 'Remover Assistente da loja?').getByRole('button', { name: 'Remover ferramenta' }).click()
  await expect(tools).not.toContainText('Assistente da loja')
})

test('what a new bot answers with is chosen with the accounts', async ({ page }) => {
  await openSettings(page)
  const choice = card(page, 'Contas').getByRole('combobox', { name: 'Um bot novo usa' })

  await choice.selectOption({ label: 'Codex, GPT-5.6 mini' })

  await expect(choice).toHaveValue('codex GPT-5.6 mini')
})
