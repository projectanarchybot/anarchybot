import { expect, test, type Page } from '@playwright/test'

const offer = (page: Page) => page.getByRole('article', { name: 'Sexta você entrega o relatório' })
const stopped = (page: Page) => page.getByRole('article', { name: 'O acesso ao seu e-mail foi encerrado' })

test('one thing is offered, and its button begins an ordinary request', async ({ page }) => {
  await page.goto('/?scene=offers')
  await expect(offer(page)).toContainText('Você disse isso na segunda.')
  await offer(page).getByRole('button', { name: 'Preparar' }).click()
  await expect(page).toHaveURL(/#\/conversa\//)
  await expect(page.locator('article').first()).toContainText('Preparar: Sexta você entrega o relatório.')
  await page.evaluate(() => (location.hash = '#/'))
  await expect(stopped(page)).toBeVisible()
  await expect(offer(page)).toHaveCount(0)
})

test('what is declined leaves, and a stopped app is linked again where it was', async ({ page }) => {
  await page.goto('/?scene=offers')
  await offer(page).getByRole('button', { name: 'Não, obrigado' }).click()
  await expect(offer(page)).toHaveCount(0)
  await expect(stopped(page)).toContainText('às 7:10. Nada se perdeu.')
  await stopped(page).getByRole('button', { name: 'Ativar novamente' }).click()
  await expect(page).toHaveURL(/#\/email$/)
})

test('the numbers of the week are read, and changed by asking', async ({ page }) => {
  await page.goto('/?scene=offers')
  const week = page.getByRole('region', { name: 'Uma boa semana é' })
  await expect(week).toContainText('2 de 3')
  await expect(week).toContainText('R$ 180 de R$ 250')
  await week.getByRole('button', { name: 'Mudar' }).click()
  await expect(page.getByRole('textbox', { name: 'Peça, anote ou pergunte' })).toHaveValue('Quero alterar o que define uma boa semana: ')
})

test('how often the main bot comes, and the quiet hours, are chosen in the notices', async ({ page }) => {
  await page.goto('/?scene=day#/configuracoes/sugestoes')
  const card = page.getByRole('region', { name: /^Sugestões de / })
  const on = card.getByRole('switch', { name: 'Oferecer ajuda' })
  await expect(on).not.toBeChecked()
  await on.check()
  await expect(card).toContainText('Até 3 por dia.')
  await card.getByRole('radio', { name: 'Reduzido' }).check()
  await expect(card).toContainText('Até 1 por dia.')

  await page.evaluate(() => (location.hash = '#/configuracoes/avisos'))
  const notices = page.getByRole('region', { name: 'Não perturbe' })
  const quiet = notices.getByRole('switch', { name: 'Não perturbe' })
  await quiet.check()
  await expect(quiet).toBeChecked()
  await notices.getByRole('button', { name: 'Alterar: Não perturbe' }).click()
  const hours = page.getByRole('dialog', { name: 'Não perturbe' })
  await expect(hours.getByLabel('Começa às')).toHaveValue('22:00')
  await hours.getByLabel('Termina às').fill('08:00')
  await hours.getByRole('button', { name: 'Salvar' }).click()
  await expect(notices).toContainText('08:00')
  await quiet.uncheck()
  await expect(notices).not.toContainText('08:00')
})

// Catches a topic turned off that comes back, and ideas on before anyone asked for them.
test('the topics of the suggestions are turned one by one', async ({ page }) => {
  await page.goto('/?scene=day#/configuracoes/sugestoes')
  const topics = page.getByRole('region', { name: 'Temas' })
  await expect(topics.getByRole('switch', { name: /^Ideias/ })).not.toBeChecked()
  const deadlines = topics.getByRole('switch', { name: /^Prazos/ })
  await deadlines.uncheck()
  await page.evaluate(() => (location.hash = '#/configuracoes/avisos'))
  await page.evaluate(() => (location.hash = '#/configuracoes/sugestoes'))
  await expect(deadlines).not.toBeChecked()
})
