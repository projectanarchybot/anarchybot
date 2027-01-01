import { expect, type Page } from '@playwright/test'
import { begin, createAgent, test, type RealServer, enter } from './server'

/** Nina wants to run `make` and waits for the person. */
async function asking(page: Page, server: RealServer) {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, 'use bash make')
  const card = page.getByRole('region', { name: 'Nina solicita: executar um comando' })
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
  // In the complete mode, with the steps of the answer, the time it took.
  await page.getByRole('button', { name: 'Processado em' }).click()
  await expect(page.getByText(/^Levou .+: /)).toBeVisible()
})

test('the person refuses from the first screen', async ({ page, server }) => {
  await asking(page, server)
  const conversation = page.url()
  await page.evaluate(() => (location.hash = '#/'))
  await page.getByRole('article', { name: 'Executar um comando' }).getByRole('button', { name: 'Não autorizar' }).click()
  await expect(page.getByRole('article', { name: 'Executar um comando' })).toHaveCount(0)
  await page.goto(conversation)
  await expect(said(page, 'no')).toBeVisible()
})
