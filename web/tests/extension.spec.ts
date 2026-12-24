import { expect, test } from '@playwright/test'
import { forbidden, secretWords, unlearnable } from '../../extension/forbidden'
import cases from '../../crates/browser/src/forbidden_cases.json' with { type: 'json' }
import { givenAsDrawn, imitatedPanel } from './extensionPanel'

test('the extension refuses the same addresses as the server', () => {
  for (const url of cases.forbidden) expect(forbidden(url), url).toBe(true)
  for (const url of cases.allowed) expect([url, forbidden(url), unlearnable(url, '')]).toEqual([url, false, false])
  for (const url of cases.unlearnable) expect([url, forbidden(url), unlearnable(url, '')]).toEqual([url, false, true])
  expect(secretWords('', 'Senha')).toBe(true)
  expect(secretWords('cc-number', '')).toBe(true)
  expect(secretWords('', 'pin')).toBe(true)
  expect(secretWords('', 'Opinião')).toBe(false)
})

test('links with a code, and asks again when it is refused', async ({ page }) => {
  const server = await imitatedPanel(page, { linked: false })
  await page.getByRole('textbox', { name: 'Endereço' }).fill(new URL(page.url()).host)
  await page.getByRole('textbox', { name: 'Código' }).fill('111111')
  await page.getByRole('button', { name: 'Ligar' }).click()
  await expect(page.getByRole('alert')).toContainText('O código não vale mais')
  await page.getByRole('textbox', { name: 'Código' }).fill('482913')
  await page.getByRole('button', { name: 'Ligar' }).click()
  await expect(page.getByRole('button', { name: 'Resumir esta página' })).toBeEnabled()
  expect(server.said.map((one) => one.type)).toEqual(['link', 'link'])
})

test('gives the tab, shows the bot in it and takes it back', async ({ page }) => {
  const server = await imitatedPanel(page)
  await givenAsDrawn(page)
  await expect(page.getByText('Rui está nesta aba')).toBeVisible()
  await page.getByRole('button', { name: 'Assumir' }).click()
  await expect(page.getByText('Rui está nesta aba')).toHaveCount(0)
  expect(server.said.slice(1)).toEqual([
    { type: 'give', url: 'https://cinema.exemplo.com/horarios', text: 'Resuma a página que está na minha aba.' },
    { type: 'take', why: 'person' },
  ])
})

test('keeps the page for later', async ({ page }) => {
  const server = await imitatedPanel(page)
  await page.getByRole('button', { name: 'Guardar para depois' }).click()
  await expect(page.getByText('Guardado em Para ler')).toBeVisible()
  expect(server.said.at(-1)).toEqual({ type: 'keep', url: 'https://cinema.exemplo.com/horarios', title: 'Horários' })
})

test('takes what is to be done in the tab', async ({ page }) => {
  const server = await imitatedPanel(page)
  await page.getByRole('button', { name: 'Fazer algo nesta aba' }).click()
  await page.getByRole('textbox', { name: 'O que fazer nesta aba' }).fill('veja a sessão das 20h')
  await page.keyboard.press('Enter')
  await expect(page.getByText('Rui está nesta aba')).toBeVisible()
  expect(server.said.at(-1)).toMatchObject({ type: 'give', text: 'Nesta aba: veja a sessão das 20h' })
})

test('does what the server asks of the tab, and says when the bot is done', async ({ page }) => {
  const server = await imitatedPanel(page)
  await givenAsDrawn(page)
  server.tell({ type: 'ask', id: 1, wanted: { kind: 'scroll', down: true } })
  await expect.poll(() => server.said.at(-1)).toEqual({ type: 'answer', id: 1, value: { done: true } })
  server.tell({ type: 'doing', activity: { agentId: 'rui', state: 'done', tookMs: 1 } })
  await expect(page.getByRole('link', { name: 'Ver a conversa' })).toHaveAttribute('href', /#\/conversa\/c1$/)
})

for (const [what, url, says] of [
  ['a bank', 'https://www.itau.com.br/conta', 'Nenhum bot entra nesta página.'],
  ['a tab not given', undefined, 'Para dar esta aba, clique no ícone do anarchy.'],
] as const) {
  test(`gives nothing of ${what}`, async ({ page }) => {
    await imitatedPanel(page, { url })
    await expect(page.getByText(says)).toBeVisible()
    for (const name of ['Resumir esta página', 'Guardar para depois', 'Fazer algo nesta aba']) await expect(page.getByRole('button', { name })).toBeDisabled()
  })
}
