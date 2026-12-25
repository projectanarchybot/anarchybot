import { expect, test, type Page } from '@playwright/test'
import { problemsOf } from './problems'

test.use({ permissions: ['clipboard-read', 'clipboard-write'] })

const card = (page: Page, name = 'Usar de qualquer lugar') => page.getByRole('region', { name })
const dialog = (page: Page, name: string) => page.getByRole('dialog', { name })
const press = (page: Page, name: string) => card(page).getByRole('button', { name, exact: true }).click()

async function open(page: Page, places = '') {
  await page.goto(`/?scene=still${places && `&places=${places}`}#/configuracoes/lugar`)
  await expect(card(page)).toContainText('localhost:4317')
}

test('the private network waits for the code of the window, and goes off again', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  await expect(card(page)).toContainText('Nada fica aberto na internet sem o seu sim.')
  await press(page, 'Ligar')
  const asked = dialog(page, 'Ligar nos seus aparelhos?')
  await expect(asked).toContainText('casa.rede-exemplo.ts.net')
  const code = asked.getByRole('textbox', { name: 'Código da janela do programa' })
  await code.fill('000000')
  await page.keyboard.press('Enter')
  await expect(asked.getByRole('alert')).toHaveText('Esse código não confere.')
  await code.fill('482917')
  await asked.getByRole('button', { name: 'Ligar' }).click()
  await expect(asked).toHaveCount(0)
  await expect(card(page)).toContainText('casa.rede-exemplo.ts.net')

  await press(page, 'Copiar o endereço')
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('https://casa.rede-exemplo.ts.net')
  await press(page, 'Desligar')
  await expect(card(page)).toContainText('Em casa e na rua, só para você')
  expect(problems).toEqual([])
})

test('the Wi-Fi at home waits for the code too, and shows where to open it', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  const house = card(page).getByRole('switch', { name: 'No Wi-Fi de casa' })
  await house.click()
  const asked = dialog(page, 'Ligar no Wi-Fi de casa?')
  await expect(asked).toContainText('192.168.0.10:4317')
  // Left without the code, it stays off.
  await asked.getByRole('button', { name: 'Agora não' }).click()
  await expect(house).not.toBeChecked()
  await house.click()
  await asked.getByRole('textbox', { name: 'Código da janela do programa' }).fill('482917')
  await page.keyboard.press('Enter')
  await expect(asked).toHaveCount(0)
  await expect(house).toBeChecked()
  await expect(card(page)).toContainText('192.168.0.10:4317')
  await expect(card(page).getByRole('button', { name: 'Entrar em outro aparelho' })).toBeVisible()
  await house.click()
  await expect(card(page)).toContainText('Pelo IP, só na rede de casa')
  expect(problems).toEqual([])
})

test('a computer without the program of the private network says what to install', async ({ page }) => {
  await open(page, 'missing')
  await press(page, 'Ligar')
  const missing = dialog(page, 'Falta um programa')
  await expect(missing.getByRole('listitem')).toHaveCount(3)
  await missing.getByRole('button', { name: 'Já instalei' }).click()
  await expect(missing).toBeVisible()
  await missing.getByRole('button', { name: 'Fechar' }).click()
  await expect(missing).toHaveCount(0)
})

test('what is failing is said in the card, with what to do', async ({ page }) => {
  await open(page, 'failing')
  await expect(card(page)).toContainText('O que já estava aberto continua funcionando.')
  const see = card(page).getByRole('button', { name: 'Ver' })
  await expect(card(page)).toContainText('O Tailscale saiu da conta')
  await see.first().click()
  await expect(dialog(page, 'O Tailscale saiu da conta')).toContainText('entre na sua conta')
  await page.keyboard.press('Escape')
  await expect(card(page)).toContainText('O cadeado vence em 6 dias')
  await see.last().click()
  await expect(dialog(page, 'O cadeado do site')).toContainText('porta 443')
})

test('a server of one’s own is explained with the line to run on it', async ({ page }) => {
  await open(page)
  await press(page, 'Como fazer')
  await expect(dialog(page, 'Num servidor seu')).toContainText('sh install-server.sh')
})

test('another device enters from “Acesso” by a drawing and a code, when there is where', async ({ page }) => {
  await open(page, 'on')
  await card(page, 'Acesso').getByRole('button', { name: 'Entrar em outro aparelho' }).click()
  const pairing = dialog(page, 'Entrar em outro aparelho')
  await expect(pairing.getByRole('img', { name: 'Desenho para a câmera do outro aparelho' })).toBeVisible()
  await expect(pairing).toContainText('482 913')
  await expect(pairing).toContainText(/Vale por (5:00|4:5\d)\./)
  await pairing.getByRole('button', { name: 'Fechar' }).click()

  await open(page)
  await card(page, 'Acesso').getByRole('button', { name: 'Entrar em outro aparelho' }).click()
  await expect(pairing).toContainText('Ainda não há um endereço que outro aparelho alcance.')
  await expect(pairing.getByRole('img')).toHaveCount(0)
})

const joining = (page: Page) => dialog(page, 'Ligar com a sua conta?')
const compared = (page: Page) => joining(page).getByRole('textbox', { name: 'Código para conferir no site' })

test('the computer joins the account by a code compared on its site, and leaves it', async ({ page }) => {
  await page.context().route('https://exemplo.com/**', (route) => route.fulfill({ contentType: 'text/html', body: '<title>conta</title>' }))
  const problems = problemsOf(page)
  await open(page, 'account')
  await expect(card(page)).toContainText('Sem instalar mais nada')
  await expect(card(page)).toContainText('Nada fica aberto na internet sem o seu sim.')
  await expect(card(page)).not.toContainText('Nos seus aparelhos')

  // Left as it is, the code is given up, and another is asked for.
  await press(page, 'Ligar')
  await expect(compared(page)).toHaveValue('KD7 4MQ')
  await joining(page).getByRole('button', { name: 'Agora não' }).click()
  await expect(joining(page)).toHaveCount(0)
  await press(page, 'Ligar')
  await expect(compared(page)).toHaveValue('KD7 4MQ')
  await joining(page).getByRole('button', { name: 'Copiar o link' }).click()
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('https://exemplo.com/link#KD74MQ.Zmh6rfhivXdsj8GL')

  const [site] = await Promise.all([page.waitForEvent('popup'), joining(page).getByRole('button', { name: 'Abrir o site' }).click()])
  await expect(site).toHaveURL('https://exemplo.com/link#KD74MQ.Zmh6rfhivXdsj8GL')
  await site.close()
  // Confirmed there, the question leaves and the card has the address.
  await expect(joining(page)).toHaveCount(0)
  await expect(card(page)).toContainText('casa-marina.exemplo.com')
  await press(page, 'Copiar o endereço')
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('https://casa-marina.exemplo.com')
  await expect(card(page).getByRole('button', { name: 'Entrar em outro aparelho' })).toBeVisible()
  await press(page, 'Desligar')
  await expect(card(page)).toContainText('Sem instalar mais nada')
  expect(problems).toEqual([])
})

test('from another device, joining and leaving the account take the code of the window', async ({ page }) => {
  await open(page, 'away')
  await press(page, 'Ligar')
  const code = dialog(page, 'Ligar com a sua conta?').getByRole('textbox', { name: 'Código da janela do programa' })
  await code.fill('000000')
  await page.keyboard.press('Enter')
  await expect(joining(page).getByRole('alert')).toHaveText('Esse código não confere.')
  await code.fill('482917')
  await page.keyboard.press('Enter')
  await expect(compared(page)).toHaveValue('KD7 4MQ')
  await expect(joining(page)).toHaveCount(0)

  await press(page, 'Desligar')
  const leaving = dialog(page, 'Desligar a entrada pela sua conta?')
  await leaving.getByRole('textbox', { name: 'Código da janela do programa' }).fill('482917')
  await page.keyboard.press('Enter')
  await expect(leaving).toHaveCount(0)
  await expect(card(page)).toContainText('Sem instalar mais nada')
})

test('a line that is down is said on its row, and the private network stays for who has it', async ({ page }) => {
  await open(page, 'offline')
  await expect(card(page)).toContainText('Sem internet. Tentando de novo')
  await expect(card(page)).toContainText('Parado')
  await expect(card(page)).toContainText('Em casa continua funcionando.')
  await expect(card(page).getByRole('button', { name: 'Entrar em outro aparelho' })).toHaveCount(0)

  await open(page, 'both')
  await expect(card(page)).toContainText('casa-marina.exemplo.com')
  await expect(card(page)).toContainText('casa.rede-exemplo.ts.net')
  const offs = card(page).getByRole('button', { name: 'Desligar' })
  await expect(offs).toHaveCount(2)
  // The one of the row is of the private network.
  await offs.first().click()
  await expect(card(page)).not.toContainText('Nos seus aparelhos')
  await expect(card(page)).toContainText('casa-marina.exemplo.com')
})

test('who may pretend to be the computer is said with what to do, and records unread only quietly', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, 'pretender')
  await expect(card(page).getByRole('alert')).toContainText('Desligue a entrada pela sua conta')
  await expect(card(page)).toContainText('Alguém pode se passar por este computador')
  await expect(card(page)).not.toContainText('Parado')
  await expect(card(page).getByRole('button', { name: 'Copiar o endereço' })).toHaveCount(0)
  await press(page, 'Desligar')
  await expect(card(page)).toContainText('Sem instalar mais nada')
  await expect(card(page).getByRole('alert')).toHaveCount(0)

  await open(page, 'unchecked')
  await expect(card(page)).toContainText('não dá para conferir os cadeados')
  await expect(card(page).getByRole('alert')).toHaveCount(0)
  await expect(card(page)).toContainText('casa-marina.exemplo.com')
  expect(problems).toEqual([])
})

test('someone at the door is asked about, and no key answers by accident', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still&places=arrival#/')
  const asked = dialog(page, 'É você entrando?')
  await expect(asked).toContainText('Celular Android')
  await expect(asked).toContainText('Agora, perto de Fortaleza')
  await page.keyboard.press('Enter')
  await page.keyboard.press('Space')
  await expect(asked).toBeVisible()
  await asked.getByRole('button', { name: 'Sou eu' }).click()
  await expect(asked).toHaveCount(0)

  await page.reload()
  await asked.getByRole('button', { name: 'Não fui eu' }).click()
  await expect(asked).toHaveCount(0)
  expect(problems).toEqual([])
})
