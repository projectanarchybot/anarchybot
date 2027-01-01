import { expect, test, type Page } from '@playwright/test'
import { atDrawingHour } from './drawingDay'
import { dialog, heading, press } from './named'
import { problemsOf } from './problems'
import { recorded } from './talking'

const said = (page: Page, text: string) => page.getByText(text, { exact: true })

async function open(page: Page, address: string, scene = 'things') {
  await atDrawingHour(page)
  await page.goto(`/?scene=${scene}${address}`)
}

test('many things are written at once, marked, cleared and brought back', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '#/listas')
  await expect(heading(page, 'Compras')).toBeVisible()
  const composer = page.getByRole('textbox', { name: 'Anotar em Compras' })
  await composer.fill('chá, sal e 2 pacotes de açúcar')
  await composer.press('Enter')
  for (const one of ['Chá', 'Sal', 'Açúcar']) await expect(said(page, one)).toBeVisible()

  const eggs = page.getByRole('button', { name: 'Marcar Ovos', exact: true })
  await eggs.click()
  await expect(eggs).toHaveAttribute('aria-pressed', 'true')
  await eggs.click()
  await expect(eggs).toHaveAttribute('aria-pressed', 'false')

  await press(page, 'Limpar')
  await dialog(page, 'Remover os 2 itens feitos?').getByRole('button', { name: 'Limpar' }).click()
  await expect(said(page, 'Leite')).toHaveCount(0)
  await expect(page.getByText('2 itens removidos')).toBeVisible()
  await press(page, 'Desfazer')
  await expect(said(page, 'Leite')).toBeVisible()
  expect(problems).toEqual([])
})

test('what the menu of the week asks for is put on the list, or put off', async ({ page }) => {
  await open(page, '#/listas')
  const card = page.getByRole('region', { name: 'Sugestão' })
  await expect(card).toContainText('Arroz, frango e cenoura.')
  await expect(card).toContainText('Dora comparou com a semana')
  await card.getByRole('button', { name: 'Adicionar à lista' }).click()
  for (const one of ['Arroz', 'Frango', 'Cenoura']) await expect(page.getByRole('button', { name: `Marcar ${one}`, exact: true })).toBeVisible()
  await expect(card).toHaveCount(0)

  await page.reload()
  await expect(card).toContainText('Arroz')
  await card.getByRole('button', { name: 'Agora não' }).click()
  await expect(card).toHaveCount(0)
  await page.reload()
  await expect(said(page, 'Tomate')).toBeVisible()
  await expect(card).toHaveCount(0)
})

test('without a menu nothing is suggested', async ({ page }) => {
  await open(page, '#/listas', 'day')
  await press(page, 'Usar Compras')
  await expect(heading(page, 'Compras')).toBeVisible()
  await expect(page.getByRole('region', { name: 'Sugestão' })).toHaveCount(0)
})

test('what a bot did to a list is undone from what changed', async ({ page }) => {
  await open(page, '#/listas')
  await expect(page.getByRole('button', { name: 'Marcar Tomate', exact: true })).toBeVisible()
  await press(page, 'Desfazer: Dora adicionou tomate')
  await expect(page.getByRole('button', { name: 'Marcar Tomate', exact: true })).toHaveCount(0)
})

test('a list is created, renamed, kept to oneself and removed', async ({ page }) => {
  await open(page, '#/listas')
  await press(page, 'Criar lista')
  await dialog(page, 'Criar lista').getByLabel('Nome').fill('Festa')
  await press(page, 'Salvar')
  await expect(heading(page, 'Festa')).toBeVisible()
  await expect(said(page, 'Só você vê')).toBeVisible()

  await press(page, 'Mudar a lista')
  await press(page, 'Renomear')
  await dialog(page, 'Renomear').getByLabel('Nome').fill('Aniversário')
  await press(page, 'Salvar')
  await expect(heading(page, 'Aniversário')).toBeVisible()

  await press(page, 'Mudar a lista')
  await press(page, 'Dividir com todos')
  await expect(said(page, 'Só você vê')).toHaveCount(0)

  await press(page, 'Mudar a lista')
  await press(page, 'Apagar a lista')
  await press(page, 'Apagar Aniversário')
  await expect(page.getByRole('link', { name: /Aniversário/ })).toHaveCount(0)
})

test('the search finds in every list', async ({ page }) => {
  await open(page, '#/listas')
  await page.getByRole('searchbox', { name: 'Buscar em tudo' }).fill('suculentas')
  await said(page, 'Como cuidar de suculentas').click()
  await expect(heading(page, 'Ler depois')).toBeVisible()
  await press(page, 'Já li Como cuidar de suculentas')
  await expect(page.getByRole('button', { name: 'Já li Como cuidar de suculentas' })).toHaveCount(0)
})

test('a contact says when the person talked with them, and the car how far is left', async ({ page }) => {
  await open(page, '#/listas/@contact', 'things')
  await expect(page.getByText('Oficina. Falou há 5 dias')).toBeVisible()
  await open(page, '#/listas/@upkeep', 'things')
  await expect(page.getByText('Faltam 400 km')).toBeVisible()
})

test('an empty app offers ready ones to begin from', async ({ page }) => {
  await open(page, '#/listas', 'day')
  await press(page, 'Usar Compras')
  await expect(heading(page, 'Compras')).toBeVisible()

  await page.goto('/?scene=day#/saude')
  await press(page, 'Usar Remédio')
  await expect(dialog(page, 'Novo remédio').getByLabel('Nome')).toHaveValue('Remédio')

  await page.goto('/?scene=day#/dinheiro')
  await expect(page.getByRole('list', { name: 'Para começar' }).getByRole('button')).toHaveCount(3)
})

test('the month goes back and forward, a code is copied and a subscription cancelled by a bot', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write'])
  await open(page, '#/dinheiro')
  await expect(page.getByText(/3\.418,20/)).toBeVisible()
  await expect(page.getByText(/a menos que em novembro/)).toBeVisible()
  await press(page, 'Mês anterior')
  await expect(said(page, 'Novembro')).toBeVisible()
  await expect(page.getByText(/3\.678,20/).first()).toBeVisible()
  await press(page, 'Próximo mês')
  await expect(page.getByRole('button', { name: 'Próximo mês' })).toBeDisabled()

  await press(page, 'Copiar o código de Luz')
  await expect(said(page, 'Copiado')).toBeVisible()
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('00020126-luz')

  await press(page, 'Cancelar Revista digital')
  await expect(page.getByRole('textbox', { name: 'O que você precisa' })).toHaveValue(/cancelar a assinatura Revista digital/)
})

test('an expense is written by the form, and the photo of a receipt goes to a bot', async ({ page }) => {
  await open(page, '#/dinheiro')
  await press(page, 'Anotar um gasto')
  const form = dialog(page, 'Anotar um gasto')
  await form.getByLabel('Quanto').fill('45,90')
  await form.getByLabel('Onde').fill('Livraria')
  await form.getByRole('button', { name: 'Guardar' }).click()
  await expect(form).toHaveCount(0)
  await expect(said(page, 'Livraria')).toBeVisible()
  await expect(page.getByText(/3\.464,10/)).toBeVisible()

  await press(page, 'Anotar um gasto')
  await press(page, 'Usar a foto da nota')
  await expect(page.getByRole('textbox', { name: 'O que você precisa' })).toHaveValue(/foto/)
})

test('a dose is marked and unmarked, and the summary for the doctor is asked of a bot', async ({ page }) => {
  await open(page, '#/saude')
  const night = page.getByRole('button', { name: 'Losartana das 19:30' })
  await expect(page.getByRole('button', { name: 'Losartana das 7:30' })).toHaveAttribute('aria-pressed', 'true')
  await night.click()
  await expect(night).toHaveAttribute('aria-pressed', 'true')
  await night.click()
  await expect(night).toHaveAttribute('aria-pressed', 'false')
  await expect(page.getByText('Entre 122 e 134 de máxima. A última foi 12 por 8, hoje cedo.')).toBeVisible()
  await expect(page.getByText(/Não é diagnóstico/)).toBeVisible()

  await press(page, 'Preparar resumo')
  await expect(page.getByRole('textbox', { name: 'O que você precisa' })).toHaveValue(/resumo para levar ao médico/)
})

test('what is said goes to the field of a list, and is added only when sent', async ({ page }) => {
  await open(page, '&voice=on&heard=Chá e sal.#/listas')
  const composer = page.getByRole('textbox', { name: 'Anotar em Compras' })
  await press(page, 'Falar')
  await recorded(page)
  await press(page, 'Colocar no campo')
  await expect(composer).toHaveValue('Chá e sal')
  await expect(said(page, 'Chá')).toHaveCount(0)
  await composer.press('Enter')
  for (const one of ['Chá', 'Sal']) await expect(said(page, one)).toBeVisible()
})

/** Opens the quick note and records into it, up to the choice of what to do with it. */
async function saidInNote(page: Page) {
  await page.keyboard.press('n')
  const note = dialog(page, 'Anotar')
  await note.getByRole('button', { name: 'Falar', exact: true }).click()
  await recorded(page)
  return note
}

test('a spending said aloud is shown before it is kept, and the list says how each one came', async ({ page }) => {
  await open(page, '&voice=on&heard=paguei 42 de estacionamento hoje.#/dinheiro')
  await expect(said(page, 'Hoje, pela foto da nota')).toBeVisible()
  await expect(said(page, 'Ontem, por áudio')).toBeVisible()
  const note = await saidInNote(page)
  await press(page, 'Colocar no campo')
  await expect(note.getByRole('button', { name: /Estacionamento.*42,00.*Gasto, hoje, Transporte/ })).toBeVisible()
  await note.getByRole('button', { name: 'Guardar' }).click()
  await expect(note).toHaveCount(0)
  await expect(said(page, 'Hoje, por áudio')).toBeVisible()
})

test('Escape throws a recording away and leaves the note open', async ({ page }) => {
  await open(page, '&voice=on#/dinheiro')
  await expect(page.getByText(/3\.418,20/)).toBeVisible()
  const note = await saidInNote(page)
  await page.keyboard.press('Escape')
  await expect(note.getByRole('textbox', { name: 'Anotar' })).toBeVisible()
})

test('a medicine is given a last day in its form, and the day can be taken back', async ({ page }) => {
  await open(page, '#/saude')
  const row = page.getByRole('button', { name: /^Losartana 1 comprimido/ })
  await row.click()
  const form = dialog(page, 'Mudar o remédio')
  await form.getByLabel('Até quando').fill('2099-01-10')
  await form.getByRole('button', { name: 'Guardar' }).click()
  await expect(page.getByText(/1 comprimido, até/)).toBeVisible()

  await row.click()
  await form.getByLabel('Até quando').fill('')
  await form.getByRole('button', { name: 'Guardar' }).click()
  await expect(said(page, '1 comprimido, todo dia')).toBeVisible()
})

test('the key N takes a quick note on any page, but never while typing', async ({ page }) => {
  await open(page, '#/dinheiro')
  await expect(page.getByText(/3\.418,20/)).toBeVisible()
  await page.keyboard.press('n')
  const note = dialog(page, 'Anotar')
  const field = note.getByRole('textbox', { name: 'Anotar' })
  await field.pressSequentially('paguei 180 de combustível ontem')
  await expect(note.getByRole('button', { name: /Combustível.*180,00.*Gasto, ontem, Transporte/ })).toBeVisible()
  await note.getByRole('button', { name: 'Guardar' }).click()
  await expect(note).toHaveCount(0)
  await expect(said(page, 'Combustível').first()).toBeVisible()
  await expect(page.getByText(/3\.598,20/)).toBeVisible()
})

test('what was understood of a note can be changed before it is kept', async ({ page }) => {
  await open(page, '#/listas')
  await expect(heading(page, 'Compras')).toBeVisible()
  await page.keyboard.press('n')
  const note = dialog(page, 'Anotar')
  await note.getByRole('textbox', { name: 'Anotar' }).fill('comprar manteiga')
  await note.getByRole('button', { name: /^Mudar: manteiga/i }).click()
  const form = dialog(page, 'Anotar um item')
  await form.getByLabel('Nome').fill('Manteiga sem sal')
  await form.getByRole('button', { name: 'Guardar' }).click()
  await expect(said(page, 'Manteiga sem sal')).toBeVisible()
})

test('on a phone the note opens from the lists, and a list from its line', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await open(page, '#/listas')
  const note = page.getByRole('button', { name: 'Anotar', exact: true })
  await expect(note).toHaveAttribute('aria-keyshortcuts', 'N')
  await expect(note).toHaveAttribute('title', 'Anotar (N)')
  await note.click()
  await expect(dialog(page, 'Anotar')).toBeVisible()
  await press(page, 'Fechar')
  await page.getByRole('link', { name: /Compras/ }).click()
  await expect(heading(page, 'Compras')).toBeVisible()
  await page.getByRole('link', { name: 'Voltar' }).click()
  await expect(heading(page, 'Listas')).toBeVisible()
})

test('the three apps stay off the bar until the person puts them there', async ({ page }) => {
  await open(page, '#/apps')
  const bar = page.getByRole('navigation', { name: 'Seções' })
  await expect(bar.getByRole('link', { name: 'Quadro' })).toBeVisible()
  for (const name of ['Dinheiro', 'Listas', 'Saúde']) await expect(bar.getByRole('link', { name })).toHaveCount(0)
  await press(page, 'Arrumar o menu')
  await press(page, 'Adicionar Dinheiro ao menu')
  await expect(bar.getByRole('link', { name: 'Dinheiro' })).toBeVisible()
})
