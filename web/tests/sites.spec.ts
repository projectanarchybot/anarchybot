import { expect, test, type Locator, type Page } from '@playwright/test'
import { photographed } from './photos'
import { PASSWORDS } from './sitesFile'

const card = (page: Page, name: string) => page.getByRole('region', { name })
const dialog = (page: Page, name: string) => page.getByRole('dialog', { name })
const row = (page: Page, site: string) => card(page, 'Senhas dos sites').getByRole('listitem').filter({ hasText: site })

/** Opens the form of a new password and writes how to sign in. */
async function writeNew(page: Page, site: string) {
  await card(page, 'Senhas dos sites').getByRole('button', { name: 'Guardar uma senha' }).click()
  const form = dialog(page, 'Guardar uma senha')
  // Exactly: the words under the e-mail switch speak of the site too.
  await form.getByLabel('Site', { exact: true }).fill(site)
  await form.getByLabel('Nome de usuário ou e-mail').fill('marina')
  await form.getByLabel('Senha', { exact: true }).fill('segredo')
  return form
}

async function openChange(page: Page, site: string) {
  await card(page, 'Senhas dos sites').getByRole('button', { name: `Mais em ${site}` }).click()
  await page.getByRole('button', { name: 'Mudar', exact: true }).click()
  return dialog(page, 'Mudar a senha')
}

const keep = (form: Locator) => form.getByRole('button', { name: 'Guardar', exact: true }).click()

async function openSettings(page: Page, group: 'senhas' | 'dados') {
  await page.goto(`/?scene=sites#/configuracoes/${group}`)
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
}

test('a password is kept for a site, changed and forgotten', async ({ page }) => {
  await openSettings(page, 'senhas')
  const passwords = card(page, 'Senhas dos sites')
  await expect(passwords).toContainText('marina, usada por Rui')
  await expect(passwords).toContainText('marina, ninguém usa ainda')

  const form = await writeNew(page, 'agua.exemplo.com')
  const password = form.getByLabel('Senha', { exact: true })
  await expect(password).toHaveAttribute('type', 'password')
  await form.getByRole('button', { name: 'Mostrar a senha' }).click()
  await expect(password).toHaveAttribute('type', 'text')
  await form.getByRole('switch', { name: 'Tobias' }).check()
  await keep(form)
  await expect(form).toHaveCount(0)
  await expect(row(page, 'agua.exemplo.com')).toContainText('marina, usada por Tobias')

  const changing = await openChange(page, 'agua.exemplo.com')
  await expect(changing.getByLabel('Senha', { exact: true })).toHaveValue('')
  await changing.getByLabel('Nome de usuário ou e-mail').fill('marina.souza')
  await keep(changing)
  await expect(passwords).toContainText('marina.souza, usada por Tobias')

  await passwords.getByRole('button', { name: 'Mais em agua.exemplo.com' }).click()
  // Of this card: the settings have other things to forget.
  await passwords.getByRole('button', { name: 'Esquecer' }).click()
  await dialog(page, 'Esquecer a senha de agua.exemplo.com?').getByRole('button', { name: 'Esquecer' }).click()
  await expect(passwords).not.toContainText('agua.exemplo.com')
})

test('the key of the code app is kept as dots, changed or taken away, and the row says a code is kept', async ({ page }) => {
  await openSettings(page, 'senhas')
  const passwords = card(page, 'Senhas dos sites')
  await expect(passwords).toContainText('Os bots nunca veem a senha nem o código.')
  const form = await writeNew(page, 'agua.exemplo.com')
  const key = form.getByLabel('Chave do aplicativo de códigos')
  await expect(key).toHaveValue('')
  await expect(key).toHaveAttribute('type', 'password')
  await key.fill('GEZDGNBVGY3TQOJQ')
  const byMail = form.getByRole('switch', { name: /^Pegar o código no e-mail/ })
  await expect(byMail).not.toBeChecked()
  await byMail.check()
  await keep(form)
  await expect(row(page, 'agua.exemplo.com')).toContainText('marina e código, ninguém usa ainda')

  const changing = await openChange(page, 'agua.exemplo.com')
  await expect(changing.getByRole('switch', { name: /^Pegar o código no e-mail/ })).toBeChecked()
  // Only dots stand for the key that is kept; emptied, it is taken away.
  const kept = changing.getByLabel('Chave do aplicativo de códigos')
  await expect(kept).toHaveValue('•'.repeat(16))
  await kept.fill('')
  await keep(changing)
  await expect(row(page, 'agua.exemplo.com')).toContainText('marina, ninguém usa ainda')
})

test('without a mailbox the code by e-mail cannot be turned on, and the line says why', async ({ page }) => {
  await page.goto('/?scene=still#/configuracoes/senhas')
  await card(page, 'Senhas dos sites').getByRole('button', { name: 'Guardar uma senha' }).click()
  const byMail = dialog(page, 'Guardar uma senha').getByRole('switch', { name: /^Pegar o código no e-mail/ })
  await expect(byMail).toHaveAccessibleName(/Conecte antes uma conta no app E-mail/)
  await expect(byMail).toBeDisabled()
})

test('only the chosen passwords of a browser are brought, and the banks come unmarked', async ({ page }) => {
  await openSettings(page, 'senhas')
  const passwords = card(page, 'Senhas dos sites')
  await expect(passwords).toContainText('mercadoexemplo.com')
  await passwords.locator('input[type=file]').setInputFiles(PASSWORDS)

  const choosing = dialog(page, 'Quais senhas trazer?')
  await expect(choosing.getByRole('checkbox', { name: /banco\.exemplo\.com/ })).not.toBeChecked()
  await expect(choosing).toContainText('Banco: melhor deixar de fora')
  await choosing.getByRole('checkbox', { name: /escola/ }).uncheck()
  await choosing.getByRole('searchbox').fill('luz')
  await expect(choosing.getByRole('checkbox')).toHaveCount(1)
  await choosing.getByRole('button', { name: 'Trazer 2' }).click()
  await expect(choosing).toHaveCount(0)
  await expect(passwords).not.toContainText('banco.exemplo.com')
})

test('the details and the card of the person are written, and the card forgotten', async ({ page }) => {
  await openSettings(page, 'dados')
  const data = card(page, 'Seus dados')
  await expect(data).toContainText('Rua das Acácias, 120')

  await data.getByRole('button', { name: /^Endereço de casa/ }).click()
  const address = dialog(page, 'Endereço de casa')
  await address.getByLabel('Rua e número').fill('Rua dos Ipês, 8')
  await address.getByRole('button', { name: 'Guardar', exact: true }).click()
  await expect(data).toContainText('Rua dos Ipês, 8')

  await data.getByRole('button', { name: /^Cartão final 4021/ }).click()
  const form = dialog(page, 'Cartão')
  await form.getByRole('button', { name: 'Esquecer o cartão' }).click()
  await dialog(page, 'Esquecer o cartão?').getByRole('button', { name: 'Esquecer o cartão' }).click()
  await expect(data.getByRole('button', { name: /^Cartão Somente com/ })).toBeVisible()

  await data.getByRole('button', { name: /^Cartão Somente com/ }).click()
  await form.getByLabel('Número do cartão').fill('4111 1111 1111 1111')
  await form.getByLabel('Nome no cartão').fill('Marina')
  await form.getByLabel('Vencimento (mês/ano)').fill('08/29')
  await form.getByRole('button', { name: 'Guardar', exact: true }).click()
  await expect(data).toContainText('Cartão final 1111')
})

test('the ceilings of a card kept are set without typing its number again', async ({ page }) => {
  await openSettings(page, 'dados')
  const data = card(page, 'Seus dados')
  const kept = data.getByRole('button', { name: /^Cartão final 4021/ })
  await kept.click()
  const form = dialog(page, 'Cartão')
  await form.getByLabel('Teto por compra').fill('150,00')
  await keep(form)
  await expect(form).toHaveCount(0)

  await kept.click()
  await expect(form.getByLabel('Teto por compra')).toHaveValue('150,00')
  await expect(form.getByLabel('Teto por dia')).toHaveValue('')
})

test('a hidden word is listed covered, shown when asked and taken off the list', async ({ page }) => {
  await openSettings(page, 'dados')
  await card(page, 'Seus dados').getByRole('button', { name: /^Palavras escondidas/ }).click()
  const form = dialog(page, 'Palavras escondidas')
  await form.getByLabel(/^Palavra para esconder/).fill('abacaxi')
  await form.getByRole('button', { name: 'Esconder' }).click()
  await expect(form.getByRole('listitem')).toContainText('••••')
  await expect(form).not.toContainText('abacaxi')

  await form.getByRole('button', { name: 'Mostrar' }).click()
  await expect(form.getByRole('listitem')).toContainText('abacaxi')
  await form.getByRole('button', { name: 'Remover' }).click()
  await expect(form.getByRole('listitem')).toHaveCount(0)
})

test('what is written to sign in goes to the site, not to the conversation', async ({ page }) => {
  await page.goto('/?scene=sites#/conversa/luz')
  const asking = card(page, 'Entrar em luz.exemplo.com')
  await expect(asking).toContainText('Vai direto para o site. Tobias não vê.')
  await asking.getByLabel('Nome de usuário ou e-mail').fill('marina')
  await asking.getByLabel('Senha', { exact: true }).fill('segredo-da-luz')
  await expect(asking.getByRole('switch', { name: 'Guardar para a próxima vez' })).toBeChecked()
  await asking.getByRole('button', { name: 'Entrar' }).click()
  await expect(asking).toHaveCount(0)
  await expect(page.getByRole('main')).not.toContainText('segredo-da-luz')
})

test('a purchase names the site and the amount, and asks for the code each time', async ({ page }) => {
  await page.goto('/?scene=sites#/conversa/petshop')
  const asking = card(page, 'Pagar R$ 84,90 em petshop.exemplo.com?')
  await expect(asking).toContainText('Cartão final 4021')
  await expect(asking).toContainText('Marina, vence 08/29')
  const code = asking.getByLabel('Código de trás do cartão')
  await code.fill('000')
  await asking.getByRole('button', { name: 'Pagar R$ 84,90' }).click()
  await expect(asking.getByRole('alert')).toHaveText('O valor da página mudou. Nada foi pago.')
  await code.fill('739')
  await asking.getByRole('button', { name: 'Pagar R$ 84,90' }).click()
  await expect(asking).toHaveCount(0)
})

test('the same forms wait on the first screen, and can be refused there', async ({ page }) => {
  await page.goto('/?scene=sites')
  await expect(page.getByRole('button', { name: 'Entrar', exact: true })).toBeVisible()
  await expect(page.getByLabel('Código de trás do cartão')).toBeVisible()
  await page.getByRole('button', { name: 'Agora não' }).click()
  await expect(page.getByLabel('Nome de usuário ou e-mail')).toHaveCount(0)
})

test('on a phone each is a group of its own, and who only watches has neither', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=sites#/configuracoes')
  await page.getByRole('link', { name: /^Seus dados/ }).click()
  await expect(card(page, 'Senhas dos sites')).toContainText('mercadoexemplo.com')

  await page.goto('/?scene=viewer#/configuracoes')
  await expect(page.getByRole('link', { name: /^Dispositivos/ })).toBeVisible()
  await expect(page.getByRole('link', { name: /^Senhas dos sites|^Seus dados/ })).toHaveCount(0)
})

test('what looks like a password waits, and goes only as the person says', async ({ page }) => {
  await page.goto('/?scene=sites#/conversa/petshop')
  const field = page.getByRole('textbox', { name: 'Peça, anote ou pergunte' })
  const warning = page.getByRole('alertdialog', { name: 'Isto parece uma senha' })
  await field.fill('a senha do mercado é Girassol#2026')
  await field.press('Enter')
  await expect(field).toHaveValue('a senha do mercado é ••••••••')
  // Left on the way that sends nothing.
  await expect(warning.getByRole('button', { name: 'Cancelar' })).toBeFocused()
  await warning.getByRole('button', { name: 'Cancelar' }).click()
  await expect(field).toHaveValue('a senha do mercado é Girassol#2026')

  await field.press('Enter')
  await warning.getByRole('button', { name: 'Guardar em Senhas' }).click()
  const form = dialog(page, 'Guardar uma senha')
  await expect(form.getByLabel('Senha', { exact: true })).toHaveValue('Girassol#2026')
  await form.getByRole('textbox', { name: 'Site' }).fill('mercado.exemplo.com')
  await keep(form)
  await expect(warning).toHaveCount(0)
  await expect(field).toHaveValue('')
  await expect(page.getByText('a senha do mercado é [guardada em Senhas]')).toBeVisible()
  await expect(page.getByText('Girassol#2026')).toHaveCount(0)
})

test('a site is left one at a time or all at once', async ({ page }) => {
  await openSettings(page, 'senhas')
  const logins = card(page, 'Sites com login')
  await logins.getByRole('button', { name: 'Sair de mercado.exemplo.com' }).click()
  await expect(logins).not.toContainText('mercado.exemplo.com')
  await logins.getByRole('button', { name: 'Sair de todos' }).click()
  await dialog(page, 'Sair de todos os sites?').getByRole('button', { name: 'Sair de todos' }).click()
  await expect(logins).toContainText('Os bots não estão conectados a nenhum site.')
})

test('the address of the browser offers what was opened before', async ({ page }) => {
  await page.goto('/?scene=sites#/navegador/luz')
  await page.getByRole('textbox', { name: 'Endereço' }).click()
  await expect(page.getByRole('combobox', { name: 'Endereço' })).toBeFocused()
  await expect(page.locator('datalist option')).toHaveCount(3)
})

/** The demonstration opens no file: any bytes stand for one, and `errada` for a wrong password. */
const CERTIFICATE = { name: 'marina.pfx', mimeType: 'application/x-pkcs12', buffer: Buffer.alloc(2000) }

async function certificateForm(page: Page) {
  await card(page, 'Senhas dos sites').getByRole('button', { name: 'Enviar certificado digital' }).click()
  return dialog(page, 'Certificado digital')
}

/** Chooses as a person does, by the button, so that the control of the browser is never needed. */
async function chooseFile(page: Page, button: Locator, size: number, name = CERTIFICATE.name) {
  const chooser = page.waitForEvent('filechooser')
  await button.click()
  await (await chooser).setFiles({ ...CERTIFICATE, name, buffer: Buffer.alloc(size) })
}

async function sendCertificate(page: Page, password: string, size = CERTIFICATE.buffer.length) {
  const form = await certificateForm(page)
  await chooseFile(page, form.getByRole('button', { name: /^Escolher arquivo/ }), size)
  await form.getByLabel('Senha do arquivo').fill(password)
  await keep(form)
  return form
}

test('a certificate is sent, says whose it is with the number covered, and is forgotten', async ({ page }) => {
  await openSettings(page, 'senhas')
  const passwords = card(page, 'Senhas dos sites')
  const form = await sendCertificate(page, 'certa')
  await expect(form).toHaveCount(0)
  const kept = row(page, 'MARINA EXEMPLO')
  await expect(kept).toContainText('e-CPF ***.000.000-**')
  await expect(kept).toContainText('válido até')
  await expect(kept).toContainText('sem bot autorizado')

  await passwords.getByRole('button', { name: 'Mais em MARINA EXEMPLO' }).click()
  await page.getByRole('button', { name: 'Mudar', exact: true }).click()
  const changing = dialog(page, 'Quem usa o certificado')
  // Who may use it changes without the file being sent again.
  await expect(changing.getByLabel('Senha do arquivo')).toHaveCount(0)
  await changing.getByRole('switch', { name: 'Tobias' }).check()
  await keep(changing)
  await expect(kept).toContainText('usado por Tobias')

  await passwords.getByRole('button', { name: 'Mais em MARINA EXEMPLO' }).click()
  await passwords.getByRole('button', { name: 'Esquecer' }).click()
  await dialog(page, 'Esquecer o certificado de MARINA EXEMPLO?').getByRole('button', { name: 'Esquecer' }).click()
  await expect(passwords).not.toContainText('MARINA EXEMPLO')
})

test('a wrong password and a file too big say so, and the form stays', async ({ page }) => {
  await openSettings(page, 'senhas')
  const form = await sendCertificate(page, 'errada')
  await expect(form.getByRole('alert')).toHaveText('A senha não corresponde a este arquivo.')
  await form.getByRole('button', { name: 'Fechar' }).click()
  const big = await sendCertificate(page, 'certa', 70_000)
  await expect(big.getByRole('alert')).toHaveText('Este arquivo é grande demais para ser um certificado.')
  await expect(card(page, 'Senhas dos sites')).not.toContainText('MARINA EXEMPLO')
})

test('the file of a certificate is chosen by a button of ours, by keyboard too, and its name is cut to fit', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await openSettings(page, 'senhas')
  const form = await certificateForm(page)
  await expect(form.locator('input[type=file]')).toBeHidden()

  // Without a file, the refusal is said of the button, which takes the cursor.
  await keep(form)
  const choose = form.getByRole('button', { name: /^Escolher arquivo/ })
  await expect(form.getByRole('alert')).toHaveText('Escolha o arquivo do certificado.')
  await expect(choose).toHaveAccessibleDescription(/Escolha o arquivo do certificado\./)
  await expect(choose).toBeFocused()

  const name = `certificado-${'marina-exemplo-'.repeat(8)}.pfx`
  const chooser = page.waitForEvent('filechooser')
  await page.keyboard.press('Enter')
  await (await chooser).setFiles({ ...CERTIFICATE, name })
  const change = form.getByRole('button', { name: /^Trocar arquivo/ })
  await expect(change).toHaveAccessibleDescription(name)
  await expect(form.getByRole('alert')).toHaveCount(0)
  expect(await form.getByText(name).evaluate((shown) => shown.scrollWidth > shown.clientWidth)).toBe(true)
  expect(await form.evaluate((window) => window.scrollWidth <= window.clientWidth)).toBe(true)

  await chooseFile(page, change, CERTIFICATE.buffer.length)
  await expect(change).toHaveAccessibleDescription(CERTIFICATE.name)
})

test('on a phone, what is said of a certificate fits in two lines', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await openSettings(page, 'senhas')
  await expect(await sendCertificate(page, 'certa')).toHaveCount(0)
  const said = row(page, 'MARINA EXEMPLO').getByText(/válido até/)
  await expect(said).toContainText('sem bot autorizado')
  // Two lines of 18 px.
  expect((await said.boundingBox())!.height).toBeLessThanOrEqual(36)
})

const certificates = async (page: Page) => {
  await openSettings(page, 'senhas')
  await sendCertificate(page, 'certa')
  await row(page, 'MARINA EXEMPLO').scrollIntoViewIfNeeded()
}
photographed('the certificate kept among the passwords', 'certificado', certificates)
photographed('the certificate that cannot be opened', 'certificado-senha', async (page) => {
  await openSettings(page, 'senhas')
  await sendCertificate(page, 'errada')
})
