import { expect } from '@playwright/test'
import { begin, bringIn, composer, createAgent, say, test, enter } from './server'

test('someone invited takes part, then only reads, and then is out', async ({ page, server, browser }) => {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, 'echo Oi.')
  const people = () => page.evaluate(() => (location.hash = '#/configuracoes/pessoas'))
  const { bia, context } = await bringIn(page, browser)
  await bia.evaluate(() => (location.hash = '#/conversas'))
  await expect(composer(bia)).toBeVisible()
  await say(bia, 'echo Tudo.')

  await page.evaluate(() => (location.hash = '#/conversas'))
  await expect(page.getByRole('heading', { name: /^Bia,/ })).toBeAttached()

  await people()
  await page.getByRole('combobox', { name: 'Papel de Bia' }).selectOption('viewer')
  await expect(bia.getByText('Seu papel aqui é só ver.')).toBeVisible()
  await expect(composer(bia)).toHaveCount(0)

  await page.getByRole('button', { name: 'Mais sobre Bia' }).click()
  await page.getByRole('button', { name: 'Remover pessoa' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Remover pessoa' }).click()
  await expect(bia.getByRole('textbox', { name: 'Código de 6 números' })).toBeVisible()
  await context.close()
})
