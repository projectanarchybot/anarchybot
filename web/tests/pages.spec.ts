import { expect, test, type Page } from '@playwright/test'
import { atDrawingHour } from './drawingDay'
import { dialog, heading, press } from './named'
import { problemsOf } from './problems'
import { filesCopy, publicCopy } from './publicCopy'

async function open(page: Page, address: string, scene = 'pages') {
  await atDrawingHour(page)
  await page.goto(`/?scene=${scene}${address}`)
}

test('the latest page shows beside the list, which can be searched', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '#/paginas')

  await expect(heading(page, 'Viagem para Recife')).toBeVisible()
  await expect(page.getByText('Rui mantém atualizada. Atualizada hoje, 9:14')).toBeVisible()
  await page.getByRole('searchbox', { name: 'Buscar uma página' }).fill('vacina')
  await expect(page.getByRole('link', { name: /Plano de estudo/ })).toHaveCount(0)
  await page.getByRole('link', { name: /Vacinas do Thor/ }).click()
  await expect(heading(page, 'Vacinas do Thor')).toBeVisible()
  expect(problems).toEqual([])
})

test('a line is ticked and the numbers of a chart are read as a table', async ({ page }) => {
  await open(page, '#/paginas/viagem')

  const line = page.getByRole('checkbox', { name: 'Escolher o traslado' })
  await line.check()
  await expect(line).toBeChecked()

  await press(page, 'Ver os números em tabela')
  await expect(page.getByRole('cell', { name: 'R$ 842' })).toBeVisible()
  await press(page, 'Ver o gráfico')
  await expect(page.getByRole('img', { name: /Passagem R\$ 842/ })).toBeVisible()
})

test('a change asked of one block goes to the bot with the block it is of', async ({ page }) => {
  await open(page, '#/paginas/viagem')

  await press(page, 'Mudar aqui: Dias')
  const asked = dialog(page, 'Mudar aqui')
  await asked.getByRole('textbox', { name: 'O que mudar' }).fill('Troca a tarde por museu')
  await asked.getByRole('button', { name: 'Enviar' }).click()

  await expect(page.getByText('(Na página “Viagem para Recife” (viagem), mude só o bloco 4.)')).toBeVisible()
})

test('a button says what it does before doing it, and can be left for every day', async ({ page }) => {
  await open(page, '#/paginas/viagem')

  await press(page, 'Atualizar preços')
  const asked = dialog(page, 'Atualizar os preços?')
  await expect(asked.getByText('Rui procura os preços de novo')).toBeVisible()
  await asked.getByRole('switch', { name: /Fazer todo dia, às 7:00/ }).check()
  await asked.getByRole('button', { name: 'Atualizar', exact: true }).click()

  await expect(page.getByRole('paragraph').filter({ hasText: 'Procure de novo os preços da viagem para Recife.' })).toBeVisible()
  await page.evaluate(() => (location.hash = '#/rotinas'))
  await expect(page.getByText('Viagem para Recife').first()).toBeVisible()
})

test('a link is off until asked for, shown once and turned off', async ({ page }) => {
  await open(page, '#/paginas/viagem')

  await press(page, 'Compartilhar')
  const share = dialog(page, 'Compartilhar esta página')
  const on = share.getByRole('switch', { name: /Link para ver/ })
  await expect(on).not.toBeChecked()
  await on.check()
  await expect(share.getByRole('textbox', { name: 'Link' })).toHaveValue(/\/p\/demo$/)
  await share.getByRole('button', { name: 'Fechar' }).click()

  await press(page, 'Compartilhar')
  await expect(share.getByRole('button', { name: 'Gerar outro link' })).toBeVisible()
  await on.uncheck()
  await expect(share.getByRole('button', { name: 'Gerar outro link' })).toHaveCount(0)
})

test('a page is removed only after a yes', async ({ page }) => {
  await open(page, '#/paginas/thor')

  await press(page, 'Mais')
  await press(page, 'Remover')
  await dialog(page, 'Remover esta página?').getByRole('button', { name: 'Remover' }).click()

  await expect(page.getByRole('link', { name: /Vacinas do Thor/ })).toHaveCount(0)
})

test('what a bot shows in a conversation is answered by touch and kept as a page', async ({ page }) => {
  await open(page, '#/conversa/casa')
  await page.getByRole('checkbox', { name: 'Café' }).check()
  await press(page, 'Pronto, 3 marcados')
  await expect(page.getByText('Pronto, marquei: Leite, Ração do Thor, Café.')).toBeVisible()

  await page.evaluate(() => (location.hash = '#/conversa/luz'))
  await press(page, 'Guardar como página')
  await expect(page.getByRole('link', { name: 'Abrir a página' })).toBeVisible()
})

test('what a bot already made is on its page, the pinned first', async ({ page }) => {
  await open(page, '#/agentes/rui')

  await page.getByRole('radio', { name: 'O que já fez' }).check()
  await expect(page.getByRole('button', { name: 'Desafixar Viagem para Recife' })).toBeVisible()
  await press(page, 'Fixar Roteiro de Olinda')
  await expect(page.getByRole('button', { name: 'Desafixar Roteiro de Olinda' })).toBeVisible()
  await page.getByRole('radio', { name: 'Fotos' }).check()
  await expect(page.getByRole('link', { name: /Mapa dos bairros/ })).toBeVisible()
  await expect(page.getByRole('link', { name: /Roteiro/ })).toHaveCount(0)
})

test('with no page yet there are three ready ones to begin from', async ({ page }) => {
  await open(page, '#/paginas', 'still')

  await press(page, 'Usar Uma viagem')

  await expect(dialog(page, 'Nova conversa').getByRole('textbox', { name: 'O que você precisa' })).toHaveValue('Faça uma página para planejar minha viagem.')
})

test('a link of files gives each one to keep', async ({ page }) => {
  await publicCopy(page, undefined, filesCopy)
  await page.goto('/p/demo')

  await expect(heading(page, 'Viagem')).toBeVisible()
  const one = page.getByRole('listitem').filter({ hasText: 'Passagens.pdf' })
  await expect(one.getByRole('link', { name: 'Baixar' })).toHaveAttribute('href', '/p/demo/t-1/passagens')
})

test('a link asks for its password and shows a copy without buttons', async ({ page }) => {
  await publicCopy(page, 'segredo')
  await page.goto('/p/demo')

  await page.getByLabel('Senha').fill('outra')
  await press(page, 'Abrir')
  await expect(page.getByText('Essa senha não confere.')).toBeVisible()
  await page.getByLabel('Senha').fill('segredo')
  await press(page, 'Abrir')

  await expect(heading(page, 'Viagem para Recife')).toBeVisible()
  await expect(page.getByRole('button', { name: /Atualizar|Mudar aqui|Compartilhar/ })).toHaveCount(0)
  await expect(page.getByRole('checkbox', { name: 'Pagar o hotel' })).toBeDisabled()
})
