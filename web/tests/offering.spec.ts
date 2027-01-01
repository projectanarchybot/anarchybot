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
  const card = page.getByRole('region', { name: 'Oferecer ajuda' })
  const on = card.getByRole('switch', { name: 'Oferecer ajuda' })
  await expect(on).not.toBeChecked()
  await on.check()
  await expect(card).toContainText('Até 3 vezes por dia.')
  await card.getByRole('radio', { name: 'Baixa' }).check()
  await expect(card).toContainText('Até 1 vez por dia.')

  await page.evaluate(() => (location.hash = '#/configuracoes/avisos'))
  const notices = page.getByRole('region', { name: 'Avisos' })
  const quiet = notices.getByRole('switch', { name: 'Não perturbe' })
  await quiet.check()
  await expect(notices.getByLabel('Começa às')).toHaveValue('22:00')
  await notices.getByLabel('Termina às').fill('08:00')
  await expect(notices).toContainText('08:00')
  await quiet.uncheck()
  await expect(notices.getByLabel('Começa às')).toHaveCount(0)
})
