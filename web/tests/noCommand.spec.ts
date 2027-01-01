/** Each moment where a screen asked for a command before, as it is now: a button, or nothing to do. */

import { expect, test, type Page } from '@playwright/test'
import { photographed } from './photos'
import { card, dialog, disconnectTelegram } from './regions'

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
  await expect(page.getByRole('button', { name: 'Tentar de novo: Claude' })).toBeEnabled()
})

photographed('the first screen once signed in', 'sc-primeira-ligado', async (page) => {
  await first('notool')(page)
  await signIn(page)
  await expect(page.getByText('Conectado com a sua conta').first()).toBeVisible()
})

photographed('the card of the accounts', 'sc-cartao-conta', async (page) => {
  await page.goto('/?scene=signin#/configuracoes/modelos')
  await expect(card(page, 'Contas')).toContainText('Falta entrar')
})

photographed('signing in to another tool on its page', 'sc-ferramenta-entrar', async (page) => {
  await page.goto('/?scene=still#/configuracoes')
  await card(page, 'Outras ferramentas').getByRole('button', { name: 'Pôr outra ferramenta' }).click()
  await dialog(page, 'Pôr outra ferramenta').getByRole('button', { name: 'Instalar' }).first().click()
  await dialog(page, 'Instalar o Kimi Code?').getByRole('button', { name: 'Instalar' }).click()
  await dialog(page, 'Instalando o Kimi Code').getByRole('button', { name: 'Entrar' }).click()
  await expect(dialog(page, 'Entrar no Kimi Code')).toContainText('WXYZ-9K2Q')
})

photographed('restoring a copy', 'sc-restaurar', async (page) => {
  await page.goto('/?scene=still#/configuracoes/backup')
  await card(page, 'Backup').getByRole('button', { name: 'Restaurar' }).click()
  await expect(dialog(page, 'Restaurar um backup')).toBeVisible()
})

photographed('confirming by the account who it is', 'sc-sou-eu', async (page) => {
  await page.goto('/?scene=still&places=linked#/configuracoes')
  await card(page, 'O programa').getByRole('switch', { name: 'Não deixar o computador dormir' }).click()
  await expect(dialog(page, 'Não deixar o computador dormir?')).toBeVisible()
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
  await page.getByRole('button', { name: 'Ligar', exact: true }).click()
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

test('asking a bot for help opens a conversation with the request written', async ({ page }) => {
  await linkEmail(page, 'marina@nada.exemplo.com')
  await page.getByRole('button', { name: 'Ligar', exact: true }).click()
  await page.getByRole('button', { name: 'Pedir ajuda a um bot' }).click()
  await expect(page.getByRole('textbox')).toHaveValue(/Não foi possível conectar meu e-mail/)
})

photographed('tying the chat of Telegram', 'sc-telegram', async (page) => {
  await page.goto('/?scene=still#/configuracoes')
  const form = await disconnectTelegram(page)
  await form.getByLabel('Token do bot').fill('123456:test-token')
  await page.keyboard.press('Enter')
  await expect(form.getByRole('link', { name: 'Abrir no Telegram' })).toBeVisible()
})

photographed('tying the chat of WhatsApp', 'sc-whatsapp', async (page) => {
  await page.goto('/?scene=still#/configuracoes')
  await card(page, 'Onde avisar').getByRole('button', { name: /^WhatsApp/ }).click()
  const form = dialog(page, 'WhatsApp')
  await form.getByLabel('Identificação do número').fill('100000000000001')
  await form.getByLabel('Chave de acesso').fill('test-key')
  await form.getByLabel('Chave secreta do aplicativo').fill('test-secret')
  await page.keyboard.press('Enter')
  await expect(form.getByRole('link', { name: 'Abrir no WhatsApp' })).toBeVisible()
})

test('a restore that stops halfway says so, and can be tried again', async ({ page }) => {
  await page.route('**/own-copy', (route) => route.abort())
  await page.goto('/?scene=still#/configuracoes/backup')
  await card(page, 'Backup').getByRole('button', { name: 'Restaurar' }).click()
  const copies = dialog(page, 'Restaurar um backup')
  await copies.getByRole('radio', { name: /Um arquivo meu/ }).check()
  await copies.getByRole('button', { name: 'Continuar' }).click()
  await copies.locator('input[type="file"]').setInputFiles({ name: 'casa.anbcopy', mimeType: 'application/octet-stream', buffer: Buffer.from('x') })
  await copies.getByRole('button', { name: 'Continuar' }).click()
  await expect(copies.getByRole('alert')).toBeVisible()
  await expect(copies.getByRole('button', { name: 'Continuar' })).toBeEnabled()
})
