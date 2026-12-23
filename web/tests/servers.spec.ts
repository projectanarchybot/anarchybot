import { expect, test, type Page } from '@playwright/test'
import { keepServer } from './keptServers'
import { problemsOf } from './problems'
import { card, dialog } from './regions'

const SIZES = [
  ['wide', { width: 1440, height: 900 }],
  ['a phone', { width: 390, height: 844 }],
] as const

async function open(page: Page) {
  await page.goto('/?scene=still#/configuracoes/lugar')
  return card(page, 'Seus servidores')
}

for (const [width, size] of SIZES) {
  test(`another server is kept, renamed and forgotten, ${width}`, async ({ page }) => {
    const problems = problemsOf(page)
    await page.setViewportSize(size)
    const servers = await open(page)
    await expect(servers).toContainText('Você está aqui')
    await expect(await keepServer(page, 'Loja', 'loja.exemplo.com')).toHaveCount(0)
    await expect(servers).toContainText('loja.exemplo.com')

    await servers.getByRole('button', { name: 'Mais opções de Loja' }).click()
    await page.getByRole('button', { name: 'Mudar o nome' }).click()
    const renaming = dialog(page, 'Mudar o nome')
    await renaming.getByRole('textbox').fill('<b>Oficina</b>')
    await page.keyboard.press('Enter')
    // A name is words, never markup.
    await expect(servers.getByText('<b>Oficina</b>')).toBeVisible()

    await servers.getByRole('button', { name: 'Mais opções de <b>Oficina</b>' }).click()
    await page.getByRole('button', { name: 'Apagar' }).click()
    await expect(servers).not.toContainText('loja.exemplo.com')
    expect(problems).toEqual([])
  })
}

test('an address that does not serve is refused, and Abrir goes to the one kept', async ({ page }) => {
  const servers = await open(page)
  const form = await keepServer(page, 'Fora', 'http://exemplo.com')
  await expect(form.getByRole('alert')).toHaveText('Esse endereço não serve. Sem https://, só um endereço de casa.')
  await form.getByRole('button', { name: 'Cancelar' }).click()

  await keepServer(page, 'Loja', 'loja.exemplo.com')
  await page.route('https://loja.exemplo.com/**', (route) => route.fulfill({ contentType: 'text/html', body: '<!doctype html><title>Loja</title>' }))
  await servers.getByRole('button', { name: 'Abrir' }).click()
  // The same window goes there, and nothing of this entry is in the address.
  await expect(page).toHaveURL('https://loja.exemplo.com/')
  await expect(page).toHaveTitle('Loja')
})

test('the card speaks English', async ({ browser }) => {
  const page = await browser.newPage({ locale: 'en-US' })
  await page.goto('/?scene=still#/configuracoes/lugar')
  await expect(card(page, 'Your servers')).toContainText('You are here')
  await page.close()
})
