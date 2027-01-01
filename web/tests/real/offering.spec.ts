import { expect } from '@playwright/test'
import { begin, createAgent, enter, go, press, test } from './server'

test('a date said in a conversation is offered help with before the day, and a no takes it away', async ({ page, server }) => {
  await enter(page, server)
  await createAgent(page, 'Lia')
  await go(page, '#/configuracoes/sugestoes')
  const on = page.getByRole('switch', { name: 'Oferecer ajuda' })
  await on.check()
  await expect(on).toBeChecked()
  await go(page, '#/rotinas')
  await expect(page.getByText('Oferecer ajuda')).toBeVisible()

  // Today, so that the day before has already come.
  const date = await page.evaluate(() => new Date().toLocaleDateString('sv'))
  const offered = { date, subject: 'relatório', title: 'Hoje você entrega o relatório', detail: 'Preparo um rascunho?', button: 'Preparar' }
  await go(page, '#/conversas')
  await begin(page, `tool offer_later ${JSON.stringify(offered)}`)
  await expect(page.locator('article').last()).toContainText('ok:')

  await go(page, '#/')
  const card = page.getByRole('article', { name: offered.title })
  await expect(card).toContainText(offered.detail)
  await press(page, 'Não, obrigado')
  await expect(card).toHaveCount(0)
})
