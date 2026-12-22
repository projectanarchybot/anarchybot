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
  await expect(page.getByRole('heading', { level: 1, name: 'O que vamos fazer em loja?' })).toBeVisible()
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
  await expect(page.getByRole('heading', { level: 1, name: 'O que vamos fazer em loja?' })).toBeVisible()
  await program.end()
  await expect(page.getByRole('heading', { level: 1, name: 'Sua sessão venceu' })).toBeVisible()
  await code(page).fill('482913')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { level: 1, name: 'O que vamos fazer em loja?' })).toBeVisible()
})
