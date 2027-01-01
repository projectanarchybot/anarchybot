import { expect, test, type Page } from '@playwright/test'
import { atMeetingDay } from './drawingDay'
import { problemsOf } from './problems'

const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()
const topics = (page: Page) => page.getByRole('main').getByRole('listitem')

async function marked(page: Page) {
  await atMeetingDay(page)
  await page.goto('/?scene=meet#/conversa/loja')
  await page.getByRole('link', { name: 'Começar uma reunião' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Reunião de segunda' })).toBeVisible()
  await expect(page.getByText('Lia montou com o que ficou aberto na semana.')).toBeVisible()
}

test('the phone of a group opens the meeting, where the agenda and who takes part are changed', async ({ page }) => {
  const problems = problemsOf(page)
  await marked(page)
  await expect(page.getByText('A reunião faz cerca de 12 pedidos.')).toBeVisible()
  await expect(topics(page)).toHaveCount(5)

  const out = page.getByRole('switch', { name: /^Nina, agenda/ })
  await expect(out).not.toBeChecked()
  await out.check()
  await expect(page.getByRole('switch', { name: /^Nina, agenda Prepara a sua parte/ })).toBeChecked()
  await expect(page.getByRole('switch', { name: /^Lia, conduz e anota/ })).toBeDisabled()

  await press(page, 'Adicionar um assunto')
  const dialog = page.getByRole('dialog', { name: 'Assunto' })
  await dialog.getByRole('textbox', { name: 'Sobre o quê' }).fill('Feriado')
  await dialog.getByRole('combobox', { name: 'De quem' }).selectOption({ label: 'Rui' })
  await press(page, 'Salvar')
  await expect(topics(page)).toHaveCount(6)
  await expect(topics(page).last()).toContainText('Feriado')

  await page.getByRole('button', { name: 'Mover Estoque' }).press('ArrowUp')
  await expect(topics(page).nth(1)).toContainText('Estoque')
  await expect(page.getByRole('button', { name: 'Mover Estoque' })).toBeFocused()

  await topics(page).last().getByRole('button', { name: /Feriado/ }).last().click()
  await press(page, 'Remover da pauta')
  await expect(topics(page)).toHaveCount(5)

  await expect(page.getByRole('combobox', { name: 'Dia' })).toHaveValue('1')
  await page.getByRole('radio', { name: 'Todo dia' }).check()
  await expect(page.getByRole('combobox', { name: 'Dia' })).toHaveCount(0)
  await expect(page.getByLabel('Hora')).toHaveValue('09:00')
  expect(problems).toEqual([])
})

test('it goes on in the conversation and ends in a record, of which only what is confirmed goes to the board', async ({ page }) => {
  const problems = problemsOf(page)
  await marked(page)
  await press(page, 'Começar agora')
  await expect(page).toHaveURL(/#\/conversa\/loja$/)

  const agenda = page.getByRole('region', { name: 'Pauta' })
  await expect(agenda).toContainText('Dora, agora')
  await expect(page.getByText('Café em grão')).toBeVisible()
  await expect(page.getByRole('region', { name: 'Combinado até agora' })).toContainText('Ivo, até quarta')
  await press(page, 'Passar a vez')
  await expect(agenda).toContainText('Tobias, agora')

  await press(page, 'Encerrar')
  const record = page.getByRole('region', { name: 'Reunião de segunda, 18 min' })
  await expect(record).toContainText('Comprar café para duas semanas')
  await expect(record).toContainText('Dora, hoje')
  // What was said is folded under the record.
  await expect(page.locator('article')).toHaveCount(0)
  await press(page, 'Ver o que foi dito')
  await expect(page.locator('article')).toHaveCount(2)
  await press(page, 'Esconder o que foi dito')

  await expect(record.getByRole('switch', { name: 'Adiar o boleto do aluguel' })).not.toBeChecked()
  await record.getByRole('switch', { name: 'Escrever a promoção' }).uncheck()
  await expect(record.getByRole('button', { name: 'Adicionar 2 ao Quadro' })).toBeVisible()
  await record.getByRole('switch', { name: 'Escrever a promoção' }).check()
  await record.getByRole('button', { name: 'Adicionar 3 ao Quadro' }).click()
  await expect(record).toContainText('Dora, hoje, no Quadro')
  await expect(record.getByRole('button', { name: /no Quadro$/ })).toHaveCount(0)
  await expect(record.getByRole('switch')).toHaveCount(1)
  expect(problems).toEqual([])
})

test('where calls can be made it is held by voice: who speaks in the middle, the others around', async ({ page }) => {
  const problems = problemsOf(page)
  await atMeetingDay(page)
  await page.goto('/?scene=meet&voice=on&call=speaking#/reuniao/loja')
  await press(page, 'Começar agora')
  await expect(page).toHaveURL(/#\/ligacao\/loja$/)
  await expect(page.getByRole('heading', { level: 1, name: 'Reunião de segunda' })).toBeAttached()
  await expect(page.getByText('Dora, estoque e compras')).toBeVisible()
  await expect(page.getByText('Sugiro comprar para duas semanas')).toBeVisible()
  const round = page.getByRole('list', { name: 'Quem participa' })
  await expect(round.getByRole('listitem').filter({ hasText: 'Tobias' })).toContainText('Pede a palavra')
  await expect(round.getByRole('listitem').filter({ hasText: 'Lia' })).toContainText('Anota')
  await expect(page.getByRole('region', { name: 'Pauta' })).toContainText('Dora, agora')

  await press(page, 'Passar a vez')
  await expect(page.getByText('Tobias, dinheiro')).toBeVisible()

  // A touch gives the floor, as saying the name does.
  await round.getByRole('button', { name: /^Rui/ }).click()

  // Left in the middle, it goes on, and the person can come back to it.
  await page.getByRole('link', { name: 'Voltar à conversa sem desligar' }).click()
  await expect(page).toHaveURL(/#\/conversa\/loja$/)
  await expect(page.getByText('@Rui, sua vez.')).toBeVisible()
  await page.getByRole('link', { name: 'Voltar à ligação' }).click()

  await press(page, 'Encerrar')
  await expect(page).toHaveURL(/#\/conversa\/loja$/)
  await expect(page.getByRole('button', { name: 'Adicionar 3 ao Quadro' })).toBeVisible()
  expect(problems).toEqual([])
})

test('on a phone the agenda of the meeting going on is one touch away', async ({ page }) => {
  const problems = problemsOf(page)
  await page.setViewportSize({ width: 390, height: 844 })
  await marked(page)
  await press(page, 'Começar agora')
  await expect(page.getByText('Estoque, 2 de 4')).toBeVisible()
  await press(page, 'Ver a pauta')
  const dialog = page.getByRole('dialog', { name: 'Pauta' })
  await expect(dialog).toContainText('Faltam 11 min')
  await expect(dialog).toContainText('Promoção de quinta')
  expect(problems).toEqual([])
})
