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

/** The card of a program with a service of accounts, which shows no address. */
async function openAccount(page: Page, places: string) {
  await page.goto(`/?scene=still&places=${places}#/configuracoes/lugar`)
  await expect(card(page)).toBeVisible()
}

/** The made-up site of the accounts. Where the page was sent is in its address. */
const site = (page: Page) => page.context().route('https://exemplo.com/**', (route) => route.fulfill({ contentType: 'text/html', body: '<title>conta</title>' }))

test('the computer joins the account on its site, which sends it back in, and leaves it', async ({ page }) => {
  await site(page)
  const problems = problemsOf(page)
  await openAccount(page, 'account')
  await expect(card(page)).toContainText('Com ela você abre este servidor de qualquer lugar.')
  await expect(card(page)).not.toContainText('localhost')
  await expect(card(page)).not.toContainText('Nos seus aparelhos')
  await press(page, 'Entrar')
  await expect(page).toHaveURL(/^https:\/\/exemplo\.com\/join#/)

  await page.goto('/?scene=still&places=account#/joined/de-fora')
  await expect(card(page)).toContainText('ma…a@exemplo.com')
  await expect(card(page)).toContainText('Ligado')
  await expect(page).toHaveURL(/#\/configuracoes\/lugar$/)
  await expect(card(page)).toContainText('Para usar em outro aparelho, entre nele com esta conta.')
  await expect(card(page).getByRole('button', { name: /Copiar|Entrar em outro aparelho|Desligar/ })).toHaveCount(0)
  await press(page, 'Sair da conta')
  await expect(card(page)).toContainText('Com ela você abre este servidor')
  expect(problems).toEqual([])
})

test('the devices that came in through the account are listed, and each one leaves', async ({ page }) => {
  const problems = problemsOf(page)
  await openAccount(page, 'linked')
  await expect(card(page)).toContainText('Chrome · Android')
  await expect(card(page)).toContainText('Chrome · Windows')
  await card(page).getByRole('button', { name: 'Sair', exact: true }).first().click()
  const asked = dialog(page, 'Encerrar Chrome · Android?')
  await expect(asked).toContainText('entrar nele com a sua conta')
  await asked.getByRole('button', { name: 'Sair', exact: true }).click()
  await expect(card(page)).not.toContainText('Chrome · Android')
  await expect(card(page)).toContainText('Chrome · Windows')
  // No other device is brought in by a code, nor a server by what is typed.
  await expect(card(page, 'Acesso').getByRole('button', { name: 'Entrar em outro aparelho' })).toHaveCount(0)
  await expect(card(page, 'Seus servidores').getByRole('button', { name: 'Pôr um servidor' })).toHaveCount(0)
  await expect(card(page, 'Seus servidores').getByRole('button', { name: 'Abrir o site' })).toBeVisible()
  expect(problems).toEqual([])
})

test('from another device, leaving is confirmed with the account, once', async ({ page }) => {
  await site(page)
  await openAccount(page, 'remote')
  await press(page, 'Sair da conta')
  const leaving = dialog(page, 'Sair da conta?')
  await expect(leaving).toContainText('confirme que é você com a sua conta')
  await expect(leaving.getByRole('textbox')).toHaveCount(0)
  await leaving.getByRole('button', { name: 'Confirmar com a minha conta' }).click()
  await expect(page).toHaveURL(/^https:\/\/exemplo\.com\/confirm#/)

  await page.goto('/?scene=still&places=remote#/confirmed/sim.assinado')
  await expect(card(page)).toContainText('Com ela você abre este servidor')
  await expect(page).toHaveURL(/#\/configuracoes\/lugar$/)

  // What was kept is gone: another confirmation, of a page loaded again, does nothing.
  await page.goto('about:blank')
  await page.goto('/?scene=still&places=remote#/confirmed/outro.assinado')
  await expect(page).not.toHaveURL(/confirmed/)
  await page.evaluate(() => (location.hash = '#/configuracoes/lugar'))
  await expect(card(page)).toContainText('Ligado')
})

test('a computer open to others takes the code of its window before joining', async ({ page }) => {
  await site(page)
  await openAccount(page, 'away')
  await press(page, 'Entrar')
  const asked = dialog(page, 'Entrar na sua conta?')
  const code = asked.getByRole('textbox', { name: 'Código da janela do programa' })
  await code.fill('000000')
  await page.keyboard.press('Enter')
  await expect(asked.getByRole('alert')).toHaveText('Esse código não confere.')
  await code.fill('482917')
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(/^https:\/\/exemplo\.com\/join#/)
})

test('without internet, joining says so and is given up without a dead button', async ({ page }) => {
  await openAccount(page, 'unreached')
  await press(page, 'Entrar')
  await expect(card(page)).toContainText('Sem internet. Tentando de novo')
  await press(page, 'Agora não')
  await expect(card(page).getByRole('button', { name: 'Entrar', exact: true })).toBeVisible()
})

test('a new server asks for the account first, and goes on once in it', async ({ page }) => {
  await site(page)
  const problems = problemsOf(page)
  await page.goto('/?scene=first&places=account#/')
  await expect(page.getByRole('heading', { level: 1, name: 'Entre na sua conta' })).toBeVisible()
  await expect(page.getByRole('textbox')).toHaveCount(0)
  await page.getByRole('button', { name: 'Entrar', exact: true }).click()
  await expect(page).toHaveURL(/^https:\/\/exemplo\.com\/join#/)

  await page.goto('/?scene=first&places=account#/joined/de-fora')
  await expect(page.getByRole('heading', { level: 1, name: 'Entre na sua conta da IA' })).toBeVisible()
  expect(problems).toEqual([])
})

test('a new server with no internet goes on without the account when asked', async ({ page }) => {
  await page.goto('/?scene=first&places=unreached#/')
  await page.getByRole('button', { name: 'Entrar', exact: true }).click()
  await expect(page.getByRole('alert')).toHaveText('Sem internet. Tentando de novo')
  await page.getByRole('button', { name: 'Agora não' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Entre na sua conta da IA' })).toBeVisible()
})

test('who got in is told on any page, until answered', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still&places=entered#/')
  await expect(page.getByRole('status').filter({ hasText: 'Celular Android entrou' })).toContainText('Se não foi você')
  await page.getByRole('button', { name: 'Sou eu' }).click()
  await expect(page.getByText('Celular Android entrou')).toHaveCount(0)
  await page.reload()
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
  await expect(page.getByText('Celular Android entrou')).toHaveCount(0)
  expect(problems).toEqual([])
})

test('the extension asking in the tab is answered with a code good once', async ({ page }) => {
  await page.goto('/?scene=still&places=linked#/')
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
  const code = await page.evaluate(
    () =>
      new Promise<string>((done) => {
        addEventListener('message', (event) => {
          const said = event.data as { anarchy?: string; code?: string }
          if (said.anarchy === 'extension-code' && said.code) done(said.code)
        })
        // Asked until heard: the page starts to listen a moment after it is drawn.
        const ask = () => postMessage({ anarchy: 'link-extension' }, location.origin)
        setInterval(ask, 200)
        ask()
      }),
  )
  expect(code).toBe('482913')
})

test('a line that is down is said on the row of the server', async ({ page }) => {
  await openAccount(page, 'offline')
  await expect(card(page)).toContainText('Sem internet. Tentando de novo')
  await expect(card(page)).toContainText('Parado')
  await expect(card(page)).toContainText('Neste computador continua funcionando.')
  await expect(card(page).getByRole('button', { name: 'Sair da conta' })).toHaveCount(0)

  await openAccount(page, 'both')
  await expect(card(page)).toContainText('Nos seus aparelhos')
  await expect(card(page)).not.toContainText('rede-exemplo')
  await press(page, 'Desligar')
  await expect(card(page)).not.toContainText('Nos seus aparelhos')
  await expect(card(page)).toContainText('Ligado')
})

test('who may pretend to be the computer is said with what to do, and records unread only quietly', async ({ page }) => {
  const problems = problemsOf(page)
  await openAccount(page, 'pretender')
  await expect(card(page).getByRole('alert')).toContainText('Saia da conta')
  await expect(card(page)).toContainText('Alguém pode se passar por este computador')
  await expect(card(page)).not.toContainText('Parado')
  await press(page, 'Sair da conta')
  await expect(card(page)).toContainText('Com ela você abre este servidor')
  await expect(card(page).getByRole('alert')).toHaveCount(0)

  await openAccount(page, 'unchecked')
  await expect(card(page)).toContainText('não dá para conferir os cadeados')
  await expect(card(page).getByRole('alert')).toHaveCount(0)
  await expect(card(page)).toContainText('Ligado')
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
