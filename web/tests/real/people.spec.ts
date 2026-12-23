import { expect } from '@playwright/test'
import { begin, composer, createAgent, say, test, enter } from './server'

test('someone invited takes part, then only reads, and then is out', async ({ page, server, browser }) => {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, 'echo Oi.')
  const people = () => page.evaluate(() => (location.hash = '#/configuracoes/pessoas'))
  await people()
  await page.getByRole('textbox', { name: 'Nome ou e-mail' }).fill('bia@exemplo.com')
  await page.getByRole('button', { name: 'Criar convite' }).click()
  const link = await page.locator('code', { hasText: '#invite=' }).textContent()

  const other = await browser.newContext()
  const bia = await other.newPage()
  await bia.goto(link ?? '')
  await bia.getByRole('textbox', { name: 'Nome' }).fill('Bia')
  await bia.getByRole('button', { name: 'Entrar' }).click()
  await expect(bia).not.toHaveURL(/invite/)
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
  await other.close()
})

test('a link for several lets in, and who is not to use a bot no longer finds it', async ({ page, server, browser }) => {
  await enter(page, server)
  await createAgent(page, 'Nina')
  const nina = page.url()
  await page.evaluate(() => (location.hash = '#/configuracoes/pessoas'))
  const invite = page.getByRole('region', { name: 'Convidar alguém' })
  await invite.getByRole('radio', { name: 'Várias' }).check()
  await invite.getByLabel('Até quantas').fill('2')
  await invite.getByRole('combobox', { name: 'Entram como' }).selectOption('member')
  await invite.getByRole('button', { name: 'Criar link' }).click()
  const link = (await invite.locator('code', { hasText: '#invite=' }).textContent()) ?? ''

  const other = await browser.newContext()
  const caio = await other.newPage()
  await caio.goto(link)
  await caio.getByRole('textbox', { name: 'Nome' }).fill('Caio')
  await caio.getByRole('button', { name: 'Entrar' }).click()
  await expect(caio).not.toHaveURL(/invite/)
  await expect(page.getByText(/1 de 2 entraram/)).toBeVisible()
  await invite.getByRole('button', { name: 'Desligar o link' }).click()
  await expect(page.getByText(/1 de 2 entraram/)).toHaveCount(0)

  const sharing = page.getByRole('region', { name: 'O que vocês dividem' })
  await sharing.getByRole('switch', { name: /^Seus gastos/ }).check()
  await expect(sharing.getByRole('switch', { name: /^Seus gastos/ })).toBeChecked()

  await caio.goto(nina)
  await expect(caio.getByRole('textbox', { name: 'Nome' })).toHaveValue('Nina')
  await page.goto(nina)
  const uses = page.getByRole('region', { name: 'Quem usa Nina' })
  await uses.getByRole('radio', { name: 'Só eu' }).check()
  await expect(uses.getByRole('radio', { name: 'Só eu' })).toBeChecked()
  await caio.reload()
  await expect(caio.getByText('Não deu para abrir este bot.')).toBeVisible()
  await other.close()
})
