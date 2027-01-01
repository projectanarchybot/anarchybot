import { expect, test, type Page } from '@playwright/test'
import { problemsOf } from './problems'
import { ADDRESS, card, dialog } from './regions'

const SIZES = [
  ['wide', { width: 1440, height: 900 }],
  ['a phone', { width: 390, height: 844 }],
] as const

async function open(page: Page) {
  await page.goto('/?scene=still&places=linked#/configuracoes/servidores')
  return card(page, 'Seus servidores')
}

for (const [width, size] of SIZES) {
  test(`a server kept before is renamed and forgotten, ${width}`, async ({ page }) => {
    const problems = problemsOf(page)
    await page.setViewportSize(size)
    const servers = await open(page)
    await expect(servers).toContainText('Você está aqui')
    await expect(servers.getByText('Loja', { exact: true })).toBeVisible()
    await expect(servers).not.toContainText(ADDRESS)

    await servers.getByRole('button', { name: 'Mais opções de Loja' }).click()
    await page.getByRole('button', { name: 'Mudar o nome' }).click()
    const renaming = dialog(page, 'Mudar o nome')
    await renaming.getByRole('textbox').fill('<b>Oficina</b>')
    await page.keyboard.press('Enter')
    // A name is words, never markup.
    await expect(servers.getByText('<b>Oficina</b>')).toBeVisible()

    await servers.getByRole('button', { name: 'Mais opções de <b>Oficina</b>' }).click()
    await page.getByRole('button', { name: 'Apagar' }).click()
    await expect(servers).not.toContainText('Oficina')
    expect(problems).toEqual([])
  })
}

test('Abrir goes to the one kept, and the others are listed on the site of the account', async ({ page }) => {
  const servers = await open(page)
  await expect(servers.getByRole('button', { name: 'Abrir o site' })).toBeVisible()
  await page.route('https://loja.exemplo.com/**', (route) => route.fulfill({ contentType: 'text/html', body: '<!doctype html><title>Loja</title>' }))
  await servers.getByRole('button', { name: 'Abrir', exact: true }).click()
  // The same window goes there, and nothing of this entry is in the address.
  await expect(page).toHaveURL('https://loja.exemplo.com/')
  await expect(page).toHaveTitle('Loja')
})

test('the card speaks English', async ({ browser }) => {
  const page = await browser.newPage({ locale: 'en-US' })
  await page.goto('/?scene=still#/configuracoes/servidores')
  await expect(card(page, 'Your servers')).toContainText('You are here')
  await page.close()
})
