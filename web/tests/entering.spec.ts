import { expect, test, type Page } from '@playwright/test'
import { signedOut } from './signedOut'

const code = (page: Page) => page.getByRole('textbox', { name: 'Código de 6 números' })
const submit = (page: Page) => page.getByRole('button', { name: 'Entrar', exact: true })

test('typing, erasing and pasting make up the code, and a wrong one says so', async ({ page }) => {
  const program = await signedOut(page, [{ status: 401 }])
  await page.goto('/')
  await expect(page.getByRole('heading', { level: 1, name: 'Entrar no anarchy' })).toBeVisible()
  await expect(code(page)).toBeFocused()
  await expect(code(page)).toHaveAttribute('autocomplete', 'one-time-code')
  await code(page).pressSequentially('12a3')
  await page.keyboard.press('Backspace')
  await expect(code(page)).toHaveValue('12')
  await expect(submit(page)).toBeDisabled()

  await code(page).fill('482 913')
  await expect(code(page)).toHaveValue('482913')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('alert')).toContainText('Esse código não confere')
  await expect(code(page)).toHaveValue('')
  await expect(code(page)).toBeFocused()
  await code(page).fill('111111')
  await submit(page).click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(/^(Bom dia|Boa tarde|Boa noite)/)
  expect(program.seen).toEqual(['482913', '111111'])
})

test('after too many tries says how long to wait, and then lets try again', async ({ page }) => {
  await signedOut(page, [{ status: 429, headers: { 'Retry-After': '2' } }])
  await page.goto('/')
  await code(page).fill('000000')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('alert')).toContainText('Muitas tentativas. Espere')
  await expect(submit(page)).toBeDisabled()
  await expect(submit(page)).toBeEnabled({ timeout: 6000 })
})

test('a server that cannot be reached is said, and tried again', async ({ page }) => {
  await page.route('**/session', (route) => route.abort())
  let tries = 0
  await page.routeWebSocket('/live', (socket) => {
    tries++
    void socket.close()
  })
  await page.goto('/')
  await expect(page.getByRole('heading', { level: 1, name: 'Não consegui falar com o programa' })).toBeVisible()
  await expect.poll(() => tries).toBeGreaterThan(2)
})

test('a session the server ends goes back to entering, and says it expired', async ({ page }) => {
  const program = await signedOut(page)
  await page.goto('/')
  await code(page).fill('482913')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(/^(Bom dia|Boa tarde|Boa noite)/)
  await program.end()
  await expect(page.getByRole('heading', { level: 1, name: 'Sua sessão venceu' })).toBeVisible()
  await code(page).fill('482913')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(/^(Bom dia|Boa tarde|Boa noite)/)
})

test('who came through the account waits for the person, and gets in once they say yes', async ({ page }) => {
  const program = await signedOut(page, [], 'waiting')
  await page.goto('/')
  await expect(page.getByRole('heading', { level: 1, name: 'Confirme que é você' })).toBeVisible()
  await expect(page.getByRole('main')).toContainText('num aparelho que já entra em “Casa”')
  program.answer(true)
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(/^(Bom dia|Boa tarde|Boa noite)/)
  expect(program.seen).toEqual([])
})

test('who waits at the door may type the code of the program instead', async ({ page }) => {
  const program = await signedOut(page, [{ status: 401 }], 'waiting')
  await page.goto('/')
  const field = page.getByRole('textbox', { name: 'Ou use o código da janela do programa' })
  await expect(submit(page)).toBeDisabled()
  await field.fill('000000')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('alert')).toContainText('Esse código não confere')
  await field.fill('482 917')
  await submit(page).click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(/^(Bom dia|Boa tarde|Boa noite)/)
  expect(program.seen).toEqual(['000000', '482917'])
})

test('where the server takes it, who waits confirms by e-mail on the site, and types no code', async ({ page }) => {
  await page.context().route('https://exemplo.com/**', (route) => route.fulfill({ contentType: 'text/html', body: '<title>conta</title>' }))
  await signedOut(page, [], 'waiting', 'https://exemplo.com/sure#marca')
  await page.goto('/')
  await expect(code(page)).toHaveCount(0)
  await expect(page.getByRole('textbox')).toHaveCount(0)
  const [site] = await Promise.all([page.waitForEvent('popup'), page.getByRole('button', { name: 'Confirmar pelo e-mail' }).click()])
  await expect(site).toHaveURL('https://exemplo.com/sure#marca')
  // The one that waits goes on waiting.
  await expect(page.getByRole('heading', { level: 1, name: 'Confirme que é você' })).toBeVisible()
})

test('who was told no, or did not come through the account, is shown the way to its site', async ({ page }) => {
  await page.context().route('https://exemplo.com/**', (route) => route.fulfill({ contentType: 'text/html', body: '<title>conta</title>' }))
  const program = await signedOut(page, [], 'waiting')
  await page.goto('/')
  await expect(page.getByRole('heading', { level: 1, name: 'Confirme que é você' })).toBeVisible()
  program.answer(false)
  await expect(page.getByRole('heading', { level: 1, name: 'Entrada recusada' })).toBeVisible()
  await expect(code(page)).toHaveCount(0)
  await page.getByRole('button', { name: 'Abrir o site' }).click()
  await expect(page).toHaveURL('https://exemplo.com/')
})
