import { expect, test, type Page } from '@playwright/test'
import { opensWithSources, SHEET } from './madeFile'

const asked = (page: Page) => page.getByRole('region', { name: 'Reservar a Pousada do Sol?' })

test.beforeEach(async ({ page }) => {
  await page.route('**/files/pousadas?read=1', (route) => route.fulfill(SHEET))
  await page.goto('/?scene=booking#/conversa/recife')
})

test('a sheet a bot made is opened and downloaded from its card', async ({ page }) => {
  await expect(page.getByText('Planilha, 9 pousadas com preço e nota')).toBeVisible()
  await expect(page.getByRole('link', { name: 'Baixar Pousadas em Recife' })).toHaveAttribute('href', '/files/pousadas')

  await opensWithSources(page, 'De onde veio: 4 sites', 'Guia de Boa Viagem', 'https://exemplo.example/2')
})

test('the last button is asked about with what was filled in and the page', async ({ page }) => {
  await page.route('**/approvals/*/picture', (route) => route.fulfill({ status: 404 }))
  const card = asked(page)
  await expect(card).toContainText('Preenchi tudo. Falta só o último botão.')
  await expect(card).toContainText('2 adultos e 1 criança')
  await expect(card).toContainText('R$ 1.480,00, pago lá')
  await expect(card.getByRole('button', { name: 'Autorizar sempre' })).toHaveCount(0)

  await card.getByRole('button', { name: 'Ver a página' }).click()
  const seen = page.getByRole('dialog', { name: 'A página' })
  await expect(seen).toContainText('Não há foto desta página.')
  await seen.getByRole('button', { name: 'Fechar' }).click()

  await card.getByRole('button', { name: 'Reservar', exact: true }).click()
  await expect(card).toHaveCount(0)
})

test('a booking is given up', async ({ page }) => {
  await asked(page).getByRole('button', { name: 'Não reservar' }).click()

  await expect(asked(page)).toHaveCount(0)
})
