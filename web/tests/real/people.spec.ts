import { type Browser, expect, type Page } from '@playwright/test'
import { begin, composer, createAgent, say, test, enter } from './server'

/** Another browser, in by this link under this name. */
async function joined(browser: Browser, link: string, name: string) {
  const context = await browser.newContext()
  const page = await context.newPage()
  await page.goto(link)
  await page.getByRole('textbox', { name: 'Nome' }).fill(name)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await expect(page).not.toHaveURL(/invite/)
  return { context, page }
}

/** The link of an invitation for one person, made where the people are. */
async function invitation(page: Page, address: string): Promise<string> {
  await page.getByRole('textbox', { name: 'Nome ou e-mail' }).fill(address)
  await page.getByRole('button', { name: 'Criar convite' }).click()
  return (await page.locator('code', { hasText: '#invite=' }).textContent()) ?? ''
}

test('someone invited takes part, then only reads, and then is out', async ({ page, server, browser }) => {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, 'echo Oi.')
  const people = () => page.evaluate(() => (location.hash = '#/configuracoes/pessoas'))
  await people()
  const { context: other, page: bia } = await joined(browser, await invitation(page, 'bia@exemplo.com'), 'Bia')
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

  const { context: other, page: caio } = await joined(browser, link, 'Caio')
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

test('a role with a name holds who has it to its bots at once', async ({ page, server, browser }) => {
  await enter(page, server)
  await createAgent(page, 'Nina')
  const nina = page.url()
  await createAgent(page, 'Ivo')
  const ivo = page.url()
  await page.evaluate(() => (location.hash = '#/configuracoes/pessoas'))
  const { context: other, page: caio } = await joined(browser, await invitation(page, 'caio@exemplo.com'), 'Caio')

  const roles = page.getByRole('region', { name: 'Papéis' })
  await roles.getByRole('button', { name: 'Criar papel' }).click()
  const made = page.getByRole('dialog', { name: 'Novo papel' })
  await made.getByRole('textbox', { name: 'Nome' }).fill('Visitas')
  await made.getByRole('switch', { name: 'Usar todos os bots' }).uncheck()
  await made.getByRole('switch', { name: 'Ivo' }).check()
  await made.getByRole('button', { name: 'Salvar' }).click()
  await page.getByRole('combobox', { name: 'Papel de Caio' }).selectOption({ label: 'Visitas' })

  await caio.goto(nina)
  await caio.reload()
  await expect(caio.getByText('Não deu para abrir este bot.')).toBeVisible()
  await caio.goto(ivo)
  await expect(caio.getByRole('textbox', { name: 'Nome' })).toHaveValue('Ivo')

  await page.getByRole('combobox', { name: 'Papel de Caio' }).selectOption('member')
  await roles.getByRole('button', { name: /^Visitas/ }).click()
  await page.getByRole('dialog', { name: 'Visitas' }).getByRole('button', { name: 'Apagar papel' }).click()
  await expect(roles).not.toContainText('Visitas')
  await other.close()
})
