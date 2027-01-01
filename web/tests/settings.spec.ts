import { expect, test, type Page } from '@playwright/test'
import { openSettings as open } from './openSettings'
import { tryOwnTool } from './ownTool'
import { backupCard, card, dialog, disconnectTelegram, tieWhatsapp, backupOptions, restoreCopies } from './regions'

const openSettings = (page: Page, part: string, more = '') => open(page, part, `scene=still${more}`)

test('accounts show their way in, and a key can be set and removed', async ({ page }) => {
  await openSettings(page, 'provedores')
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
  await openSettings(page, 'provedores')
  const accounts = card(page, 'Contas')
  await expect(accounts.getByRole('switch', { name: 'Trocar de conta sozinho' })).not.toBeChecked()
  await accounts.getByRole('switch', { name: 'Aguardar o limite voltar' }).check()
  await expect(accounts.getByRole('switch', { name: 'Aguardar o limite voltar' })).toBeChecked()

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
  await openSettings(page, 'provedores')
  const services = card(page, 'Outros modelos')
  await services.getByRole('button', { name: 'Novo serviço' }).click()
  const form = dialog(page, 'Novo serviço')
  await form.getByRole('textbox', { name: 'Nome' }).fill('Meu servidor')
  await form.getByRole('textbox', { name: 'Endereço' }).fill('http://localhost:9')
  await form.getByRole('button', { name: 'Testar' }).click()
  await expect(form.getByRole('status')).toHaveText('O serviço não respondeu. Tente novamente.')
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
  await openSettings(page, 'provedores')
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
  await openSettings(page, 'provedores')
  // They are kept in the store, where the settings lead.
  await page.getByRole('main').getByRole('link', { name: /^Conectores/ }).click()
  const connectors = card(page, 'Adicionados por você')
  await expect(connectors).toContainText('14 ferramentas')
  await expect(connectors).toContainText('Entrar novamente')
  await connectors.getByRole('switch', { name: 'Ativar GitHub' }).uncheck()
  await expect(connectors.getByRole('switch', { name: 'Ativar GitHub' })).not.toBeChecked()

  await page.getByRole('button', { name: 'Adicionar o seu' }).click()
  const form = dialog(page, 'Adicionar o seu')
  await form.getByRole('textbox', { name: 'Nome' }).fill('Docs')
  await form.getByRole('textbox', { name: 'Endereço' }).fill('http://localhost:9')
  await form.getByRole('button', { name: 'Salvar' }).click()
  await expect(form.getByRole('alert')).toHaveText('O serviço não respondeu. Tente novamente.')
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

test('a connector is signed in to in another tab, which comes back by itself, and left', async ({ page }) => {
  await openSettings(page, 'conectores', '&back=now')
  const connectors = card(page, 'Adicionados por você')
  await connectors.getByRole('button', { name: 'Entrar: Agenda' }).click()
  const form = dialog(page, 'Entrar em Agenda')
  await expect(form).toContainText('contas.example.com')
  const opened = page.waitForEvent('popup')
  await form.getByRole('button', { name: 'Abrir' }).click()
  await (await opened).close()
  await expect(form).toHaveCount(0)
  await expect(connectors.getByRole('switch', { name: 'Ativar Agenda' })).toBeChecked()

  await connectors.getByRole('button', { name: /^Agenda/ }).click()
  await dialog(page, 'Conector').getByRole('button', { name: 'Sair da conta' }).click()
  await dialog(page, 'Sair de Agenda?').getByRole('button', { name: 'Sair da conta' }).click()
  await expect(connectors).toContainText('Precisa entrar')
})

test('a server that registers nobody asks for the id of an app', async ({ page }) => {
  await openSettings(page, 'conectores')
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
  await openSettings(page, 'dados')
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
  await openSettings(page, 'servidor')
  const backup = backupCard(page)
  await expect(await backupOptions(page)).toContainText('14 dias seguidos com backup')
  await page.keyboard.press('Escape')
  await backup.getByRole('button', { name: 'Fazer backup' }).click()
  const copies = await restoreCopies(page)
  await expect(copies.getByRole('radio', { name: /Um arquivo meu/ })).toBeVisible()
  await expect(backup).not.toContainText('anarchy-bot')
})

test('another browser and the old link can be ended, both after asking, and no number is shown', async ({ page }) => {
  await openSettings(page, 'dispositivos')
  const access = page.getByRole('region', { name: 'Acesso', exact: true })
  await expect(access).toContainText('Você')
  await access.getByRole('button', { name: 'Encerrar' }).click()
  await dialog(page, 'Encerrar Celular?').getByRole('button', { name: 'Encerrar' }).click()
  await expect(access).not.toContainText('Celular')
  await access.getByRole('button', { name: 'Invalidar o link de acesso' }).click()
  await dialog(page, 'Invalidar o link de acesso?').getByRole('button', { name: 'Invalidar o link de acesso' }).click()
  await expect(access.getByRole('status')).toHaveText('O link antigo não dá mais acesso.')
  await expect(access).not.toContainText(/\d{6}/)
})

test('theme and language are kept by the browser, the theme already at the first paint', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' })
  await openSettings(page, 'aparencia')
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
  // The page is loaded again in the language chosen.
  await expect(page.getByRole('combobox', { name: 'Language' })).toBeVisible()
  await page.evaluate(() => (location.hash = '#/configuracoes'))
  await expect(page.getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible()
  await page.goBack()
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
  await openSettings(page, '')
  await expect(page.getByRole('link', { name: /Provedores de IA.*Claude Code e Codex em uso/s })).toBeVisible()
  await page.getByRole('link', { name: /^Aparência e conversa/ }).click()
  await expect(page.getByRole('heading', { level: 2, name: 'Tema' })).not.toHaveClass(/sr-only/)
  await page.getByRole('link', { name: 'Voltar' }).click()
  await page.getByRole('link', { name: /^Seus dados.*2 chaves guardadas/s }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Seus dados' })).toBeVisible()
  await expect(card(page, 'Cofre')).toBeVisible()
  await expect(page.getByRole('button', { name: /Chave do Pix de teste/ })).toBeVisible()
  await page.getByRole('link', { name: 'Voltar' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Configurações' })).toBeVisible()
})

test('notices are chosen for each way, and Telegram is connected by a code', async ({ page }) => {
  await openSettings(page, 'avisos')
  const notices = card(page, 'Notificar sobre')
  await expect(notices.getByRole('radio', { name: /^Tudo/ })).toBeChecked()
  await notices.getByRole('radio', { name: /^Personalizado/ }).check()
  const answers = notices.getByRole('switch', { name: /^Resposta pronta/ })
  await answers.uncheck()
  await expect(answers).not.toBeChecked()
  await notices.getByRole('radio', { name: 'Telegram' }).check()
  await expect(answers).toBeChecked()
  const places = card(page, 'Canais de aviso')
  const text = places.getByRole('switch', { name: /^Exibir prévia/ })
  await expect(text).not.toBeChecked()
  await text.check()
  await expect(text).toBeChecked()

  await expect(places).toContainText('Conversa com @seu_time_bot')
  const form = await disconnectTelegram(page)
  const token = form.getByLabel('Token do bot')
  await expect(token).toHaveAttribute('type', 'password')
  await expect(form).toContainText('aparece no Telegram')
  await token.fill('123456:test-token')
  await page.keyboard.press('Enter')
  await expect(form).toContainText('A mensagem já está escrita')
  await expect(form).not.toContainText('K7QM4XWP')
  await expect(token).toHaveCount(0)
  // The same code, drawn for the camera of a phone.
  await expect(form.getByRole('img', { name: 'Desenho que abre a conversa no Telegram' })).toBeVisible()
  await expect(form.getByRole('link', { name: 'Abrir no Telegram' })).toHaveAttribute('href', 'https://t.me/seu_time_bot?start=K7QM4XWP')
  await form.getByRole('button', { name: 'Fechar' }).last().click()
  await expect(places).toContainText('Falta abrir a conversa')
  await expect(notices.getByRole('radio', { name: 'Telegram' })).toBeVisible()
})

test('the owner links a number of WhatsApp, which then has notices of its own', async ({ page }) => {
  await openSettings(page, 'avisos')
  const notices = card(page, 'Notificar sobre')
  await notices.getByRole('radio', { name: /^Personalizado/ }).check()
  await expect(notices.getByRole('radio', { name: 'WhatsApp' })).toHaveCount(0)
  const places = card(page, 'Canais de aviso')
  const form = await tieWhatsapp(page)
  await expect(form.getByRole('link', { name: 'Abrir no WhatsApp' })).toHaveAttribute('href', 'https://wa.me/5511900000000?text=H3NP8RTA')
  await expect(form).not.toContainText('H3NP8RTA')
  // The server sets it up at the service: nothing is left to copy there.
  await expect(form.getByRole('status').filter({ hasText: 'Pronto' })).toBeVisible()
  await expect(form).not.toContainText('https://')
  await expect(form).not.toContainText('bot_request')
  await form.getByRole('button', { name: 'Fechar' }).last().click()
  await expect(places).toContainText('Falta abrir a conversa')
  // The card holds two ways: WhatsApp takes the second one only when Telegram leaves it.
  await expect(notices.getByRole('radio', { name: 'WhatsApp' })).toHaveCount(0)
  const telegram = await disconnectTelegram(page)
  await telegram.getByRole('button', { name: 'Fechar' }).first().click()
  await expect(notices.getByRole('radio', { name: 'WhatsApp' })).toBeVisible()
})

// Catches a level that does not reach every channel, and an exception kept nowhere.
test('one level is chosen for every channel, and a bot may have its own', async ({ page }) => {
  await openSettings(page, 'avisos')
  const level = card(page, 'Notificar sobre')
  await level.getByRole('radio', { name: /^Somente o que depende de mim/ }).check()
  await expect(level.getByRole('radio', { name: /^Somente o que depende de mim/ })).toBeChecked()
  const exceptions = card(page, 'Exceções')
  await exceptions.getByRole('button', { name: 'Selecionar: Adicionar exceção' }).click()
  const added = dialog(page, 'Avisar sobre')
  await added.getByRole('radio', { name: 'Tudo' }).check()
  await added.getByRole('button', { name: 'Salvar' }).click()
  await expect(exceptions.getByRole('listitem').first()).toContainText('Tudo')
  await exceptions.getByRole('button', { name: /^Alterar: / }).click()
  await dialog(page, 'Avisar sobre').getByRole('button', { name: 'Tirar exceção' }).click()
  await expect(exceptions.getByRole('button', { name: /^Alterar: / })).toHaveCount(0)
})

test('what goes to another place is told before it is downloaded', async ({ page }) => {
  await openSettings(page, 'servidor')
  await (await backupOptions(page)).getByRole('button', { name: 'Baixar tudo para mudar de lugar' }).click()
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
  await card(page, 'Outras ferramentas').getByRole('button', { name: 'Adicionar outra ferramenta' }).click()
  return dialog(page, 'Adicionar outra ferramenta')
}

test('a tool of the list is installed only after a yes, and is signed in to on its page', async ({ page }) => {
  await openSettings(page, 'provedores')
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
  await openSettings(page, 'provedores')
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
  await openSettings(page, 'provedores')
  const choice = card(page, 'Contas').getByRole('combobox', { name: 'Um bot novo usa' })

  await choice.selectOption({ label: 'Codex, GPT-5.6 mini' })

  await expect(choice).toHaveValue('codex GPT-5.6 mini')
})
