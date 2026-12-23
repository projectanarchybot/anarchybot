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
