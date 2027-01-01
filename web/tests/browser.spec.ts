import { expect, test } from '@playwright/test'
import { pictureFillsRoom } from './browserPicture'
import { problemsOf } from './problems'
import { sharedScreen } from './sharedScreen'
import { photographed } from './photos'

test('the browser of an agent is watched, taken over and given back', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still#/conversa/pix')
  await page.getByRole('button', { name: 'Mais opções' }).click()
  await page.getByRole('button', { name: 'Navegador', exact: true }).click()
  await expect(page).toHaveURL(/#\/navegador\/pix$/)

  await expect(page.getByRole('textbox', { name: 'Endereço' })).toHaveValue('loja-da-ana.exemplo/pedidos')
  await expect(page.getByRole('listitem').filter({ hasText: 'Lendo o pedido 1043' })).toContainText('1:12')
  await expect(page.getByText('Senha, código por mensagem e pagamento ficam com você.')).toBeVisible()
  const picture = page.getByRole('img', { name: 'Página aberta: Pedidos' })
  await expect(picture).toBeVisible()
  await pictureFillsRoom(page)

  await page.getByRole('button', { name: 'Assumir' }).click()
  await expect(page.getByRole('textbox', { name: 'Teclado da página' })).toBeVisible()
  await page.locator('canvas').click()
  await expect(page.getByRole('textbox', { name: 'Teclado da página' })).toBeFocused()
  await page.keyboard.press('Shift+Escape')
  await expect(page.getByRole('textbox', { name: 'Teclado da página' })).not.toBeFocused()
  await page.getByRole('button', { name: 'Devolver' }).click()
  await expect(page.getByRole('textbox', { name: 'Teclado da página' })).toHaveCount(0)

  await page.getByText('Ler a página em texto').click()
  await expect(page.getByText('1043 · Clara')).toBeVisible()
  const address = page.getByRole('textbox', { name: 'Endereço' })
  await address.fill('file:///etc/passwd')
  await address.press('Enter')
  await expect(page.getByRole('alert')).toContainText('Só endereços http e https')

  await page.getByRole('button', { name: 'Voltar à conversa' }).click()
  await expect(page).toHaveURL(/#\/conversa\/pix$/)
  expect(problems).toEqual([])
})

test('who only looks is offered no browser, even by its address', async ({ page }) => {
  await page.goto('/?scene=viewer#/navegador/pix')
  await expect(page.getByRole('main')).toBeVisible()
  await expect(page.getByRole('textbox', { name: 'Endereço' })).toHaveCount(0)
  await expect(page.getByRole('img', { name: /^Página aberta/ })).toHaveCount(0)
  const more = page.getByRole('button', { name: 'Mais opções' })
  if (await more.count()) await more.click()
  await expect(page.getByRole('button', { name: 'Navegador', exact: true })).toHaveCount(0)
})

const WATCHED = '/?scene=still#/navegador/pix'
const phone = { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true }

test('the tabs are listed, opened, gone to and closed, and a site is fetched whole', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto(WATCHED)
  await page.getByRole('button', { name: '2 abas' }).click()
  await expect(page.getByRole('button', { name: /^Pedidos/ })).toHaveAttribute('aria-current', 'page')
  await page.getByRole('button', { name: 'Nova aba' }).click()
  await expect(page.getByRole('button', { name: '3 abas' })).toBeVisible()
  await page.getByRole('button', { name: /^Como enviar/ }).click()
  await expect(page.getByRole('textbox', { name: 'Endereço' })).toHaveValue('loja-da-ana.exemplo/ajuda')
  await page.getByRole('button', { name: 'Fechar Como enviar' }).click()
  await expect(page.getByRole('button', { name: '2 abas' })).toBeVisible()
  const whole = page.getByRole('switch', { name: 'Carregar propaganda neste site' })
  await whole.click()
  await expect(whole).toBeChecked()
  expect(problems).toEqual([])
})

test('what is shown is noted, named and repeated', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto(WATCHED)
  await page.getByRole('button', { name: 'Ensinar demonstrando' }).click()
  const card = page.getByRole('region', { name: 'Demonstre para Nina' })
  await expect(card.getByRole('listitem')).toHaveText(['Abriu luz.exemplo.com', 'Entrou na conta', 'Abriu “Segunda via”', 'Esperando o próximo passo'])
  await expect(card).toContainText('Senhas e códigos não são gravados.')
  await card.getByRole('button', { name: 'Terminei' }).click()
  await page.getByRole('dialog').getByRole('textbox').fill('Segunda via da água')
  await page.getByRole('dialog').getByRole('button', { name: 'Salvar' }).click()
  await expect(card).toHaveCount(0)
  await expect(page.getByRole('region', { name: 'O que Nina aprendeu' })).toContainText('Segunda via da água')

  await page.getByRole('button', { name: 'Repetir Baixar a conta de luz' }).click()
  const repeating = page.getByRole('region', { name: 'Baixar a conta de luz' })
  await expect(repeating).toContainText('Passo 3 de 4, sem custo')
  await repeating.getByRole('button', { name: 'Parar de repetir' }).click()
  await expect(repeating).toHaveCount(0)
  await page.getByRole('button', { name: 'Esquecer Segunda via da água' }).click()
  await expect(page.getByText('Segunda via da água')).toHaveCount(0)
  expect(problems).toEqual([])
})

test('what is selected in the page is copied, and what the device holds is pasted', async ({ page, context }) => {
  const problems = problemsOf(page)
  await context.grantPermissions(['clipboard-read', 'clipboard-write'])
  await page.goto(WATCHED)
  // Only who has the browser copies and pastes.
  await expect(page.getByRole('button', { name: 'Copiar e colar' })).toHaveCount(0)
  await page.getByRole('button', { name: 'Assumir' }).click()
  await page.getByRole('button', { name: 'Copiar e colar' }).click()
  await page.getByRole('button', { name: 'Copiar da página' }).click()
  await expect(page.getByRole('status').filter({ hasText: 'Copiado.' })).toBeVisible()
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('1043 · Clara')
  expect(problems).toEqual([])
})

test('on a phone the page takes the screen, with what acts on it under the thumb', async ({ browser }) => {
  const page = await browser.newPage(phone)
  const problems = problemsOf(page)
  await page.goto(WATCHED)
  await expect(page.getByText('Nina está nesta página')).toBeVisible()
  await pictureFillsRoom(page)
  await page.getByRole('button', { name: 'Assumir' }).click()
  await expect(page.getByRole('status').filter({ hasText: 'Você está no controle' })).toBeVisible()
  await pictureFillsRoom(page)
  await page.getByRole('button', { name: 'Teclado', exact: true }).click()
  await expect(page.getByRole('textbox', { name: 'Teclado da página' })).toBeFocused()

  await page.getByRole('button', { name: '2 abas' }).click()
  await expect(page.getByRole('button', { name: 'Colar do celular' })).toBeVisible()
  await page.getByRole('button', { name: /^Como enviar/ }).click()
  await page.getByRole('button', { name: '2 abas' }).click()
  await expect(page.getByRole('textbox', { name: 'Endereço' })).toHaveValue('loja-da-ana.exemplo/ajuda')
  await page.keyboard.press('Escape')

  await page.getByRole('button', { name: 'Como usar' }).click()
  await expect(page.getByRole('heading', { name: 'Como usar' })).toBeVisible()
  await page.getByRole('button', { name: 'Fechar' }).click()
  await page.getByRole('button', { name: 'Mais', exact: true }).click()
  await expect(page.getByRole('switch', { name: 'Mover o ponteiro com o dedo' })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'O que Nina fez' })).toBeVisible()
  await page.keyboard.press('Escape')
  await page.getByRole('button', { name: 'Devolver' }).click()
  await expect(page.getByRole('button', { name: 'Assumir' })).toBeVisible()
  await page.getByRole('button', { name: 'Voltar à conversa' }).click()
  await expect(page).toHaveURL(/#\/conversa\/pix$/)
  expect(problems).toEqual([])
  await page.close()
})

test('the profiles of the browser are listed, changed, made and removed', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=nearby#/configuracoes/dados')
  const card = page.getByRole('region', { name: 'Navegador dos bots' })
  await expect(card.getByRole('button', { name: /Pessoal/ })).toContainText('Tobias, Dora e Rui')
  await expect(card.getByRole('button', { name: /Trabalho/ })).toContainText('Ivo, sai por outro endereço')

  await card.getByRole('button', { name: /Trabalho/ }).click()
  const dialog = page.getByRole('dialog', { name: 'Trabalho' })
  await expect(dialog.getByRole('textbox', { name: 'Sair por outro endereço' })).toHaveValue('https://saida.exemplo.com:8080')
  await expect(dialog.getByRole('switch', { name: /Só eu uso/ })).toBeChecked()
  await dialog.getByRole('textbox', { name: 'Nome' }).fill('Escritório')
  await dialog.getByRole('button', { name: 'Salvar' }).click()
  await expect(card.getByRole('button', { name: /Escritório/ })).toBeVisible()

  await card.getByRole('button', { name: 'Criar perfil' }).click()
  await page.getByRole('dialog').getByRole('textbox', { name: 'Nome' }).fill('Casa')
  await page.getByRole('dialog').getByRole('button', { name: 'Salvar' }).click()
  await expect(card.getByRole('button', { name: /Casa/ })).toContainText('Nenhum bot')

  await card.getByRole('button', { name: /Casa/ }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Apagar' }).click()
  await page.getByRole('dialog', { name: 'Apagar Casa?' }).getByRole('button', { name: 'Apagar' }).click()
  await expect(card.getByRole('button', { name: /Casa/ })).toHaveCount(0)
  expect(problems).toEqual([])
})

const WHEREABOUTS = '/?scene=nearby#/conversa/farmacia'

test('where the person is goes only when they say so, this once', async ({ page, context }) => {
  const problems = problemsOf(page)
  await context.grantPermissions(['geolocation'])
  await context.setGeolocation({ latitude: -23.561684, longitude: -46.655981 })
  await page.goto(WHEREABOUTS)
  const card = page.getByRole('region', { name: 'Usar sua localização agora?' })
  await expect(card).toContainText('Para achar uma farmácia aberta perto')
  await card.getByRole('button', { name: 'Só desta vez' }).click()
  await expect(card).toHaveCount(0)
  expect(problems).toEqual([])
})

test('a browser that does not let the place be seen is said, and nothing goes', async ({ page }) => {
  await page.goto(WHEREABOUTS)
  const card = page.getByRole('region', { name: 'Usar sua localização agora?' })
  await card.getByRole('button', { name: 'Só desta vez' }).click()
  await expect(card.getByRole('alert')).toContainText('O navegador não permitiu ver a sua localização.')
  await card.getByRole('button', { name: 'Não', exact: true }).click()
  await expect(card).toHaveCount(0)
})

test('a piece of the screen is chosen and attached', async ({ page }) => {
  const problems = problemsOf(page)
  await page.addInitScript(sharedScreen, false)
  await page.goto('/?scene=still#/conversa/pix')
  await page.getByRole('button', { name: 'Anexar arquivo' }).first().click()
  await page.getByRole('button', { name: 'Pedaço da tela' }).click()
  const dialog = page.getByRole('dialog', { name: 'Mostrar um pedaço da tela' })
  await dialog.getByRole('button', { name: 'Usar' }).click()
  await expect(dialog).toHaveCount(0)
  await expect(page.getByText('tela.png').first()).toBeVisible()
  expect(problems).toEqual([])
})

test('a screen that may not be seen is said', async ({ page }) => {
  await page.addInitScript(sharedScreen, true)
  await page.goto('/?scene=still#/conversa/pix')
  await page.getByRole('button', { name: 'Anexar arquivo' }).first().click()
  await page.getByRole('button', { name: 'Pedaço da tela' }).click()
  await expect(page.getByRole('alert')).toContainText('O navegador não permitiu ver a tela.')
  await page.getByRole('button', { name: 'Cancelar' }).click()
  await expect(page.getByRole('dialog')).toHaveCount(0)
})

photographed('the card of a proof', 'sem-parar-cartao', async (page) => {
  await page.goto('/?scene=proof#/conversa/pix')
  await expect(page.getByRole('button', { name: 'Marcar agora' })).toBeVisible()
})

test('the card of a proof does it now or leaves that step aside', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=proof#/conversa/pix')
  await page.getByRole('button', { name: 'Marcar agora' }).click()
  await expect(page).toHaveURL(/#\/navegador\/pix$/)
  await page.goBack()
  await page.getByRole('button', { name: 'Ignorar este' }).click()
  await expect(page.getByRole('button', { name: 'Marcar agora' })).toHaveCount(0)
  expect(problems).toEqual([])
})

test('who comes for a proof of being human has the page in their hands at once', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=proof#/pedidos')
  // What the bot wrote gives way to our own words.
  await expect(page.getByText('Marque a caixa e o trabalho continua.')).toBeVisible()
  await expect(page.getByText('Mark the box')).toHaveCount(0)

  await page.goto('/?scene=proof#/navegador/pix')
  await expect(page.getByText('Você está no controle.')).toBeVisible()
  // Given back by the person, it is not taken for them again.
  await page.getByRole('button', { name: 'Devolver' }).click()
  await expect(page.getByRole('button', { name: 'Assumir' })).toBeVisible()
  await expect(page.getByRole('textbox', { name: 'Teclado da página' })).toHaveCount(0)
  expect(problems).toEqual([])
})
