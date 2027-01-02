/** Each moment where a screen asked for a command before, as it is now: a button, or nothing to do. */

import { expect, test, type Page } from '@playwright/test'
import { pick } from './listed'
import { photographed } from './photos'
import { backupCard, card, dialog, disconnectTelegram, enterKimi, tieWhatsapp } from './regions'
import { at, turnSimple } from './simpleMode'

const first = (has: string) => async (page: Page) => page.goto(`/?scene=first&has=${has}`)
const signIn = (page: Page) => page.getByRole('button', { name: 'Entrar no Claude' }).click()

photographed('the first screen before signing in', 'sc-primeira-antes', async (page) => {
  await first('notool')(page)
  await expect(page.getByRole('button', { name: 'Entrar no Claude' })).toBeEnabled()
})

photographed('the program installing on the first screen', 'sc-primeira-instalando', async (page) => {
  await first('notool')(page)
  await signIn(page)
  await expect(page.getByRole('progressbar', { name: 'Instalando o Claude Code' })).toBeVisible()
})

photographed('an installation that failed on the first screen', 'sc-primeira-falhou', async (page) => {
  await first('nodownload')(page)
  await signIn(page)
  await expect(page.getByRole('button', { name: 'Tentar novamente: Claude' })).toBeEnabled()
})

photographed('the first screen once signed in', 'sc-primeira-ligado', async (page) => {
  await first('notool')(page)
  await signIn(page)
  // The program is installed a step each time it is asked of, before the account is entered.
  await expect(page.getByText('Conectado com a sua conta').first()).toBeVisible({ timeout: 15_000 })
})

photographed('the card of the accounts', 'sc-cartao-conta', async (page) => {
  await page.goto('/?scene=signin#/configuracoes/modelos')
  await expect(card(page, 'Contas')).toContainText('Falta entrar')
})

photographed('signing in to another tool on its page', 'sc-ferramenta-entrar', async (page) => {
  await page.goto('/?scene=still#/configuracoes/ferramentas')
  await card(page, 'Outras ferramentas').getByRole('button', { name: 'Adicionar outra ferramenta' }).click()
  await dialog(page, 'Adicionar outra ferramenta').getByRole('button', { name: 'Instalar' }).first().click()
  await dialog(page, 'Instalar o Kimi Code?').getByRole('button', { name: 'Instalar' }).click()
  const entering = await enterKimi(page)
  // The page already carries the code: there is nothing to copy.
  await expect(entering.getByRole('link', { name: 'Abrir kimi.com' })).toHaveAttribute('href', /user_code=WXYZ-9K2Q$/)
  await expect(entering.getByRole('button', { name: /Copiar/ })).toHaveCount(0)
})

photographed('restoring a copy', 'sc-restaurar', async (page) => {
  await page.goto('/?scene=still#/configuracoes/backup')
  await backupCard(page).getByRole('button', { name: 'Restaurar', exact: true }).click()
  await expect(dialog(page, 'Restaurar um backup')).toBeVisible()
})

photographed('confirming by the account who it is', 'sc-sou-eu', async (page) => {
  await page.goto('/?scene=still&places=linked#/configuracoes/servidor')
  await card(page, 'O programa').getByRole('switch', { name: 'Impedir a suspensão do computador' }).click()
  await expect(dialog(page, 'Impedir a suspensão do computador?')).toBeVisible()
})

for (const [name, opened] of [
  ['onepassword', /^1Password/],
  ['bitwarden', /^Bitwarden/],
  ['protonpass', /^Proton Pass/],
] as const)
  photographed(`the vault of ${name}`, `sc-cofre-${name}`, async (page) => {
    await page.goto('/?scene=store#/prontos/servicos')
    await page.getByRole('button', { name: opened }).click()
    await expect(page.getByRole('dialog')).toContainText('Falta o cadastro')
  })

// The services only our registration opens, where it does not yet: no step, address or code to copy.
for (const [name, opened] of [
  ['google', /^Google/],
  ['github', /^GitHub Código/],
  ['slack', /^Slack/],
] as const)
  photographed(`${name} with no registration yet`, `sc-loja-${name}-em-breve`, async (page) => {
    await page.goto('/?scene=store#/prontos/servicos')
    await page.getByRole('button', { name: opened }).click()
    const service = page.getByRole('dialog')
    await expect(service).toContainText('Disponível em breve')
    await expect(service).not.toContainText(/passo a passo|localhost|127\.0\.0\.1|[{}]/)
    await expect(service.getByRole('textbox')).toHaveCount(0)
  })

const linkEmail = async (page: Page, address: string) => {
  await page.goto('/?scene=still#/email/ligar')
  await page.getByLabel('Seu e-mail').fill(address)
  await page.getByLabel('Senha de aplicativo').fill('uma senha')
}

photographed('linking the e-mail with the address and the password alone', 'sc-conta-email', async (page) => {
  await linkEmail(page, 'marina@exemplo.com')
  await expect(page.getByLabel(/Servidor|Porta/)).toHaveCount(0)
})

photographed('an e-mail the program finds nothing of', 'sc-conta-email-nao-achou', async (page) => {
  await linkEmail(page, 'marina@nada.exemplo.com')
  await page.getByRole('button', { name: 'Conectar', exact: true }).click()
  await expect(page.getByRole('alert')).toContainText('Não foi possível localizar o servidor deste e-mail')
  await expect(page.getByLabel(/Servidor|Porta/)).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Pedir ajuda a um bot' })).toBeVisible()
})

photographed('linking the calendar with the address of the e-mail and its password', 'sc-agenda', async (page) => {
  await page.goto('/?scene=day#/agenda')
  await expect(page.getByLabel('Seu e-mail')).toBeVisible()
  await expect(page.getByRole('main').getByLabel(/Endereço|Link|Porta|Servidor/)).toHaveCount(0)
  // Reading by a link is of the advanced mode.
  await expect(page.getByRole('button', { name: 'Somente leitura, por link' })).toHaveCount(0)
})

photographed('reading a calendar by its link, in the advanced mode', 'sc-agenda-link', async (page) => {
  await page.goto('/?scene=still#/agenda/ligar')
  await expect(page.getByLabel('Seu e-mail')).toBeVisible()
  await page.getByRole('button', { name: 'Somente leitura, por link' }).click()
  await page.getByLabel('Link da agenda').fill('https://agenda.exemplo.com/feed.ics')
})

photographed('the address an outside service calls a routine at', 'sc-rotina-chamada', async (page) => {
  await page.goto('/?scene=still#/rotinas')
  await pick(page, 'Erro novo no site')
  await page.getByRole('button', { name: 'Criar novo endereço' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Criar novo endereço' }).click()
  await expect(page.getByRole('button', { name: 'Copiar a chave' })).toBeVisible()
  await expect(page.getByRole('main')).not.toContainText(/curl|Bearer/)
})

test('asking a bot for help opens a conversation with the request written', async ({ page }) => {
  await linkEmail(page, 'marina@nada.exemplo.com')
  await page.getByRole('button', { name: 'Conectar', exact: true }).click()
  await page.getByRole('button', { name: 'Pedir ajuda a um bot' }).click()
  await expect(page.getByRole('textbox', { name: 'O que você precisa' })).toHaveValue(/Não foi possível conectar meu e-mail/)
})

photographed('tying the chat of Telegram', 'sc-telegram', async (page) => {
  await page.goto('/?scene=still#/configuracoes/avisos')
  const form = await disconnectTelegram(page)
  await form.getByLabel('Token do bot').fill('123456:test-token')
  await page.keyboard.press('Enter')
  await expect(form.getByRole('link', { name: 'Abrir no Telegram' })).toBeVisible()
  // No picture for a camera: the button alone opens the chat.
  await expect(form.getByRole('img')).toHaveCount(0)
})

photographed('tying the chat of WhatsApp', 'sc-whatsapp', async (page) => {
  await page.goto('/?scene=still#/configuracoes/avisos')
  const form = await tieWhatsapp(page)
  await expect(form.getByRole('link', { name: 'Abrir no WhatsApp' })).toBeVisible()
})

test('a restore that stops halfway says so, and can be tried again', async ({ page }) => {
  await page.route('**/own-copy', (route) => route.abort())
  await page.goto('/?scene=still#/configuracoes/backup')
  await backupCard(page).getByRole('button', { name: 'Restaurar', exact: true }).click()
  const copies = dialog(page, 'Restaurar um backup')
  await copies.getByRole('radio', { name: /Um arquivo meu/ }).check()
  await copies.getByRole('button', { name: 'Continuar' }).click()
  // Without a file nothing is sent, and what is missing is said of the button that chooses it.
  await copies.getByRole('button', { name: 'Continuar' }).click()
  await expect(copies.getByRole('alert')).toHaveText('Escolha o arquivo do backup.')
  await copies.locator('input[type="file"]').setInputFiles({ name: 'casa.anbcopy', mimeType: 'application/octet-stream', buffer: Buffer.from('x') })
  await copies.getByRole('button', { name: 'Continuar' }).click()
  await expect(copies.getByRole('alert')).toBeVisible()
  await expect(copies.getByRole('button', { name: 'Continuar' })).toBeEnabled()
})

photographed('a page that does not carry the code is opened by the one button that copies it', 'sc-ferramenta-copiar', async (page) => {
  await page.goto('/?scene=still#/configuracoes/ferramentas')
  await card(page, 'Outras ferramentas').getByRole('button', { name: 'Entrar', exact: true }).click()
  await dialog(page, 'OpenCode').getByRole('button', { name: 'Entrar', exact: true }).click()
  const entering = dialog(page, 'Entrar no OpenCode')
  await expect(entering.getByRole('link', { name: 'Copiar código e abrir opencode.ai' })).toBeVisible()
  await expect(entering.getByRole('button', { name: /Copiar/ })).toHaveCount(0)
})

photographed('no tool of one’s own is written by its command', 'sc-ferramentas-escolher', async (page) => {
  await page.goto('/?scene=still#/configuracoes/ferramentas')
  await card(page, 'Outras ferramentas').getByRole('button', { name: 'Adicionar outra ferramenta' }).click()
  const picker = dialog(page, 'Adicionar outra ferramenta')
  await expect(picker.getByRole('button', { name: 'Instalar' }).first()).toBeVisible()
  await expect(picker).not.toContainText(/Uma ferramenta sua|comando/)
})

photographed('a tool of one’s own that was there is seen and removed', 'sc-ferramenta-sua', async (page) => {
  await page.goto('/?scene=still&tool=own#/configuracoes/ferramentas')
  await card(page, 'Outras ferramentas').getByRole('button', { name: /^Assistente da loja/ }).click()
  const own = dialog(page, 'Assistente da loja')
  await expect(own.getByRole('button', { name: 'Remover ferramenta' })).toBeVisible()
  await expect(own.getByRole('textbox')).toHaveCount(0)
})

test('the simple mode adds no service by its address', async ({ page }) => {
  await turnSimple(page)
  await at(page, '#/configuracoes/servicos')
  const services = card(page, 'Outros modelos')
  await expect(services).toBeVisible()
  await expect(services.getByRole('button', { name: 'Novo serviço' })).toHaveCount(0)
})

test('the simple mode asks no address to go out by for a profile of the browser', async ({ page }) => {
  await turnSimple(page)
  await at(page, '#/configuracoes/dados')
  await card(page, 'Navegador dos bots').getByRole('button', { name: 'Criar perfil' }).click()
  const profile = dialog(page, 'Novo perfil')
  await expect(profile.getByRole('textbox', { name: 'Nome' })).toBeVisible()
  await expect(profile.getByRole('textbox', { name: 'Sair por outro endereço' })).toHaveCount(0)
})

/** The window of a storage service in the simple mode, opened from the card and with two keys typed. */
async function storageService(page: Page) {
  await turnSimple(page)
  await at(page, '#/configuracoes/fora')
  const copies = card(page, 'Backup externo')
  await copies.getByLabel('Onde').selectOption('bucket')
  const place = dialog(page, 'Backup externo').filter({ hasNot: page.getByRole('region') })
  await place.getByLabel('Chave de acesso').fill('0050123456789ab0000000001')
  await place.getByLabel('Chave secreta').fill('uma-chave-secreta')
  return { copies, place }
}

photographed('keeping backups in a storage service by its name and two keys', 'sc-backup-servico', async (page) => {
  const { place } = await storageService(page)
  await expect(place.getByLabel('Serviço')).toBeVisible()
  await expect(place.getByLabel(/Endereço|Região/)).toHaveCount(0)
})

test('a storage service is saved with the two keys alone', async ({ page }) => {
  const { copies, place } = await storageService(page)
  await place.getByLabel('Serviço').selectOption({ label: 'Backblaze B2' })
  await place.getByRole('checkbox', { name: 'Guardei a chave' }).check()
  await place.getByRole('button', { name: 'Salvar' }).click()
  await expect(place).toHaveCount(0)
  await expect(copies.getByLabel('Onde')).toHaveValue('bucket')
})

const noPhoneApp = async (page: Page) => page.route('**/app/android/install', (route) => route.fulfill({ json: {} }))

test('where the browser offers no install and there is no app, nothing tells how', async ({ page }) => {
  await noPhoneApp(page)
  await page.goto('/?scene=still#/configuracoes/dispositivos')
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
  await expect(page.getByRole('main')).not.toContainText(/menu do navegador|Compartilhar/)
  await expect(card(page, 'Instalar')).toHaveCount(0)
})

const searched = async (page: Page) => {
  await page.getByRole('searchbox', { name: 'Buscar nas configurações' }).fill('instalar')
  return page.getByRole('button', { name: /^Instalar\s*Dispositivos/ })
}

test('the search leads to no card of installing that is not on the screen', async ({ page }) => {
  await noPhoneApp(page)
  await Promise.all([page.waitForResponse('**/app/android/install'), page.goto('/?scene=still#/configuracoes/dispositivos')])
  await expect(await searched(page)).toHaveCount(0)
  await page.evaluate(() => dispatchEvent(Object.assign(new Event('beforeinstallprompt'), { prompt: async () => {} })))
  await expect(await searched(page)).toBeVisible()
})

photographed('a code Codex did not take leads to the setting that lets it', 'sc-codex-ajuste', async (page) => {
  await page.goto('/?scene=signin&entry=refused#/configuracoes/modelos')
  await card(page, 'Contas').getByRole('list').first().getByRole('listitem').filter({ hasText: 'Codex' }).getByRole('button', { name: 'Instalar' }).click()
  const entering = dialog(page, 'Entrar no Codex')
  await expect(entering).toContainText('Ative a entrada por código nos ajustes de segurança e tente de novo.', { timeout: 15_000 })
  const link = entering.getByRole('link', { name: 'Abrir ajuste no ChatGPT' })
  await expect(link).toHaveAttribute('href', 'https://chatgpt.com/#settings/Security')
})

photographed('where the browser offers to install, one button does it', 'sc-instalar', async (page) => {
  await noPhoneApp(page)
  await page.goto('/?scene=still#/configuracoes/dispositivos')
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
  await page.evaluate(() => dispatchEvent(Object.assign(new Event('beforeinstallprompt'), { prompt: async () => {} })))
  await expect(card(page, 'Instalar').getByRole('button', { name: 'Instalar' })).toBeVisible()
  await expect(card(page, 'Instalar')).not.toContainText(/menu do navegador|Compartilhar/)
})

const refusedSleep = (page: Page, fix: string) => page.goto(`/?scene=still&awake=refused&fix=${fix}#/configuracoes/servidor`)
const program = (page: Page) => card(page, 'O programa')
const sleepSays = (page: Page) => expect(program(page)).not.toContainText(/Mude em Energia|configurações dele/)

photographed('a sleep the computer refused is allowed by the system itself', 'sc-suspensao-permitir', async (page) => {
  await refusedSleep(page, 'allow')
  await expect(program(page).getByRole('button', { name: 'Permitir' })).toBeVisible()
  await sleepSays(page)
})

test('allowing it turns the switch on', async ({ page }) => {
  await refusedSleep(page, 'allow')
  await program(page).getByRole('button', { name: 'Permitir' }).click()
  await expect(program(page).getByRole('switch', { name: 'Impedir a suspensão do computador' })).toBeChecked()
  await expect(program(page).getByRole('button', { name: 'Permitir' })).toHaveCount(0)
})

photographed('with no window to allow it in, the energy settings of the system are opened', 'sc-suspensao-ajustes', async (page) => {
  await refusedSleep(page, 'settings')
  await expect(program(page).getByRole('button', { name: 'Abrir ajustes' })).toBeVisible()
  await sleepSays(page)
})

photographed('away from that computer a notice is sent to it', 'sc-suspensao-aviso', async (page) => {
  await refusedSleep(page, 'away')
  await program(page).getByRole('button', { name: 'Enviar aviso' }).click()
  await expect(program(page)).toContainText('Aviso enviado.')
})
