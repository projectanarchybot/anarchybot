import { expect, type Page } from '@playwright/test'
import { type RealServer, begin, createAgent, enter, test } from './server'

/** Nina wants to run `make` and waits for the person. */
async function asking(page: Page, server: RealServer) {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, 'use bash make')
  const card = page.getByRole('region', { name: 'Nina quer rodar um comando' })
  await expect(card.getByRole('code')).toHaveText('make')
  return card
}

/** What the fake tool says after the use was allowed or not. */
const said = (page: Page, word: 'yes' | 'no') => page.locator('article').last().getByText(word, { exact: true })

test('the person allows in the conversation and the turn goes on', async ({ page, server }) => {
  const card = await asking(page, server)
  await card.getByRole('button', { name: 'Autorizar' }).click()
  await expect(said(page, 'yes')).toBeVisible()
  await expect(card).toHaveCount(0)
})

test('the person refuses from the requests screen', async ({ page, server }) => {
  await asking(page, server)
  const conversation = page.url()
  await page.evaluate(() => (location.hash = '#/pedidos'))
  await page.getByRole('article', { name: 'Rodar um comando' }).getByRole('button', { name: 'Recusar' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Nenhum pedido esperando' })).toBeVisible()
  await page.goto(conversation)
  await expect(said(page, 'no')).toBeVisible()
})
