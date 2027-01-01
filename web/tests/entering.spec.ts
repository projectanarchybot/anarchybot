import { expect, test, type Page } from '@playwright/test'
import { signedOut, SITE } from './signedOut'

const title = (page: Page, name: string) => page.getByRole('heading', { level: 1, name })
const greeting = (page: Page) => expect(page.getByRole('heading', { level: 1 })).toHaveText(/^(Bom dia|Boa tarde|Boa noite)/)
const onSite = (page: Page) => page.context().route(`${SITE}**`, (route) => route.fulfill({ contentType: 'text/html', body: '<title>conta</title>' }))

for (const [button, path] of [['Entrar', ''], ['Criar conta', 'sign-up'], ['Esqueci a senha', 'forgot']] as const) {
  test(`a server in an account offers the account and no field, and "${button}" goes to its site`, async ({ page }) => {
    await onSite(page)
    await signedOut(page)
    await page.goto('/')
    await expect(title(page, 'Entre na sua conta')).toBeVisible()
    await expect(page.getByRole('main')).toContainText('Com ela você abre este servidor de qualquer lugar.')
    await expect(page.getByRole('textbox')).toHaveCount(0)
    await page.getByRole('button', { name: button, exact: true }).click()
    await expect(page).toHaveURL(`${SITE}${path}`)
  })
}

for (const [where, here, said] of [
  ['its own computer is told to use the shortcut', true, 'Abra o anarchy pelo atalho neste computador.'],
  ['another device is told where to go, and given no way to take it', false, 'Este servidor ainda não está em uma conta. Entre na conta pelo computador em que ele foi instalado.'],
] as const) {
  test(`before there is an account, ${where}`, async ({ page }) => {
    await signedOut(page, undefined, undefined, { joined: false, here })
    await page.goto('/')
    await expect(title(page, 'Entrar no anarchy')).toBeVisible()
    await expect(page.getByRole('main')).toContainText(said)
    await expect(page.getByRole('textbox')).toHaveCount(0)
    await expect(page.getByRole('button')).toHaveCount(0)
  })
}

test('at the computer of a server in an account, the shortcut is said too, which needs no internet', async ({ page }) => {
  await signedOut(page, undefined, undefined, { joined: true, here: true, site: SITE })
  await page.goto('/')
  await expect(page.getByRole('main')).toContainText('Abra o anarchy pelo atalho neste computador.')
  await expect(page.getByRole('button', { name: 'Entrar', exact: true })).toBeVisible()
})

test('a server that cannot be reached is said, and tried again', async ({ page }) => {
  await page.route('**/session', (route) => route.abort())
  let tries = 0
  await page.routeWebSocket('/live', (socket) => {
    tries++
    void socket.close()
  })
  await page.goto('/')
  await expect(title(page, 'Não foi possível falar com o programa')).toBeVisible()
  await expect.poll(() => tries).toBeGreaterThan(2)
})

test('a session the server ends says it expired, and comes back once entered in another tab', async ({ page }) => {
  const program = await signedOut(page)
  program.answer(true)
  await page.goto('/')
  await greeting(page)
  await program.end()
  await expect(title(page, 'Sua sessão venceu')).toBeVisible()
  await expect(page.getByRole('main')).toContainText('O que você escreveu está guardado.')
  program.answer(true)
  await page.evaluate(() => window.dispatchEvent(new Event('focus')))
  await greeting(page)
})

test('who came through the account waits for the person, and gets in once they say yes', async ({ page }) => {
  const program = await signedOut(page, 'waiting')
  await page.goto('/')
  await expect(page.getByRole('heading', { level: 1, name: 'Confirme que é você' })).toBeVisible()
  await expect(page.getByRole('main')).toContainText('num aparelho que já entra em “Casa”')
  program.answer(true)
  await greeting(page)
})

test('who waits at the door is asked for no code', async ({ page }) => {
  await signedOut(page, 'waiting')
  await page.goto('/')
  await expect(page.getByRole('heading', { level: 1, name: 'Confirme que é você' })).toBeVisible()
  await expect(page.getByRole('textbox')).toHaveCount(0)
  await expect(page.getByRole('main')).not.toContainText('janela do programa')
})

test('where the server takes it, who waits confirms by e-mail on the site, and types no code', async ({ page }) => {
  await page.context().route('https://exemplo.com/**', (route) => route.fulfill({ contentType: 'text/html', body: '<title>conta</title>' }))
  await signedOut(page, 'waiting', 'https://exemplo.com/sure#marca')
  await page.goto('/')
  await expect(page.getByRole('textbox')).toHaveCount(0)
  const [site] = await Promise.all([page.waitForEvent('popup'), page.getByRole('button', { name: 'Confirmar pelo e-mail' }).click()])
  await expect(site).toHaveURL('https://exemplo.com/sure#marca')
  // The one that waits goes on waiting.
  await expect(page.getByRole('heading', { level: 1, name: 'Confirme que é você' })).toBeVisible()
})

test('who was told no, or did not come through the account, is shown the way to its site', async ({ page }) => {
  await page.context().route('https://exemplo.com/**', (route) => route.fulfill({ contentType: 'text/html', body: '<title>conta</title>' }))
  const program = await signedOut(page, 'waiting')
  await page.goto('/')
  await expect(page.getByRole('heading', { level: 1, name: 'Confirme que é você' })).toBeVisible()
  program.answer(false)
  await expect(page.getByRole('heading', { level: 1, name: 'Entrada recusada' })).toBeVisible()
  await expect(page.getByRole('textbox')).toHaveCount(0)
  await page.getByRole('button', { name: 'Abrir o site' }).click()
  await expect(page).toHaveURL('https://exemplo.com/')
})
