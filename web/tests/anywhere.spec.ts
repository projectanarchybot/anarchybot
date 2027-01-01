import { expect, test, type Page } from '@playwright/test'
import { faultless, problemsOf } from './problems'
import { programOptions } from './regions'

const card = (page: Page, name = 'Acesso de qualquer lugar') => page.getByRole('region', { name })
const dialog = (page: Page, name: string) => page.getByRole('dialog', { name })
const press = (page: Page, name: string) => card(page).getByRole('button', { name, exact: true }).click()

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
  await press(page, 'Entrar')
  await expect(page).toHaveURL(/^https:\/\/exemplo\.com\/join#/)

  await page.goto('/?scene=still&places=account#/joined/de-fora')
  await expect(card(page)).toContainText('ma…a@exemplo.com')
  await expect(card(page)).toContainText('Ativo')
  await expect(page).toHaveURL(/#\/configuracoes\/lugar$/)
  await expect(card(page)).toContainText('Para usar em outro aparelho, entre nele com esta conta.')
  await expect(card(page).getByRole('button', { name: /Copiar|Desligar/ })).toHaveCount(0)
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
  await page.evaluate(() => (location.hash = '#/configuracoes/servidores'))
  await expect(card(page, 'Seus servidores').getByRole('button', { name: 'Adicionar um servidor' })).toHaveCount(0)
  await expect(card(page, 'Seus servidores').getByRole('button', { name: 'Abrir o site' })).toBeVisible()
  await page.evaluate(() => (location.hash = '#/configuracoes/dispositivos'))
  await expect(card(page, 'Acesso')).toBeVisible()
  await expect(card(page, 'Acesso').getByRole('button', { name: 'Entrar em outro aparelho' })).toHaveCount(0)
  expect(problems).toEqual([])
})

test('from another device, leaving is confirmed with the account, once', async ({ page }) => {
  await site(page)
  await openAccount(page, 'remote')
  await press(page, 'Sair da conta')
  const leaving = dialog(page, 'Sair da conta?')
  await expect(leaving).toContainText('confirme que é você com a sua conta')
  await expect(leaving.getByRole('textbox')).toHaveCount(0)
  await expect(leaving.getByRole('button', { name: 'Abrir o site' })).toHaveCount(0)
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
  await expect(card(page)).toContainText('Ativo')
})

test('a computer open to others leaves joining to who looks after it, and asks no code', async ({ page }) => {
  await openAccount(page, 'away')
  await press(page, 'Entrar')
  const asked = dialog(page, 'Entrar na sua conta?')
  await expect(asked).toContainText('Quem o administra conecta a conta')
  await expect(asked.getByRole('textbox')).toHaveCount(0)
  await asked.getByRole('button', { name: 'Agora não', exact: true }).click()
  await expect(asked).toHaveCount(0)
})

// Catches a window that says to use the account and has nothing to press.
test('with no account to confirm by, the window that asks for it opens the site of the accounts', async ({ page }) => {
  await site(page)
  await page.goto('/?scene=still&places=away#/configuracoes/servidor')
  await (await programOptions(page)).getByRole('switch', { name: 'Impedir a suspensão do computador' }).click()
  const asked = dialog(page, 'Impedir a suspensão do computador?')
  await expect(asked).toContainText('abra o anarchy pela sua conta')
  await asked.getByRole('button', { name: 'Abrir o site' }).click()
  await expect(page).toHaveURL('https://exemplo.com/')
})

test('without internet, joining says so and is given up without a dead button', async ({ page }) => {
  await openAccount(page, 'unreached')
  await press(page, 'Entrar')
  await expect(card(page)).toContainText('Sem internet. Tentando novamente')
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
  await expect(page.getByRole('heading', { level: 1, name: 'Conecte um provedor de IA' })).toBeVisible()
  expect(problems).toEqual([])
})

test('a new server with no internet goes on without the account when asked', async ({ page }) => {
  await page.goto('/?scene=first&places=unreached#/')
  await page.getByRole('button', { name: 'Entrar', exact: true }).click()
  await expect(page.getByRole('alert')).toHaveText('Sem internet. Tentando novamente')
  await page.getByRole('button', { name: 'Agora não' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Conecte um provedor de IA' })).toBeVisible()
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
  await expect(card(page)).toContainText('Sem internet. Tentando novamente')
  await expect(card(page)).toContainText('Parado')
  await expect(card(page)).toContainText('Neste computador continua funcionando.')
  await expect(card(page).getByRole('button', { name: 'Sair da conta' })).toHaveCount(0)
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
  await expect(card(page)).toContainText('não é possível conferir os certificados')
  await expect(card(page).getByRole('alert')).toHaveCount(0)
  await expect(card(page)).toContainText('Ativo')
  expect(problems).toEqual([])
})

test('the internet of this computer is lent only once turned on', async ({ page }) => {
  const problems = problemsOf(page)
  await openAccount(page, 'lending')
  const lent = card(page).getByRole('switch')
  await expect(lent).not.toBeChecked()
  await expect(card(page)).toContainText('Só os servidores da sua conta')
  await lent.click()
  await expect(lent).toBeChecked()
  await expect(card(page)).toContainText('318 MB de 20 GB neste mês')
  await expect(card(page)).toContainText('Servidor')
  await lent.click()
  await expect(lent).not.toBeChecked()
  await faultless(page, problems)
})

test('a profile of the browser goes out by the internet of another computer', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=nearby&places=lending#/configuracoes/senhas')
  const row = page.getByRole('region', { name: 'Navegador dos bots' }).getByRole('button', { name: /Trabalho/ })
  await row.click()
  const opened = dialog(page, 'Trabalho')
  await opened.getByRole('combobox', { name: 'Usar a internet de' }).selectOption({ label: 'Casa' })
  await expect(opened.getByRole('textbox', { name: 'Sair por outro endereço' })).toBeHidden()
  const otherwise = opened.getByRole('switch', { name: /Usar a daqui quando a de Casa cair/ })
  await expect(otherwise).not.toBeChecked()
  await opened.getByRole('button', { name: 'Salvar' }).click()
  await expect(row).toContainText('sai pela internet de Casa')
  await faultless(page, problems)
})

test('the page of the browser says that the computer it goes out by does not answer', async ({ page }) => {
  await page.goto('/?scene=still&places=lending#/navegador/pix')
  await expect(page.getByRole('alert')).toContainText('A internet de Casa não responde')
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
