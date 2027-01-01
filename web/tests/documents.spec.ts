// A document that waits for a yes, read on the whole screen, slides and a board: catches a yes
// that changes nothing, a screen that cannot be left, and a board that only works with a mouse.
import { expect, test, type Page } from '@playwright/test'
import { atDrawingHour } from './drawingDay'
import { dialog, heading, press } from './named'
import { faultless, problemsOf } from './problems'

const phone = { width: 390, height: 844 }

async function open(page: Page, address: string) {
  await atDrawingHour(page)
  await page.goto(`/?scene=documents${address}`)
}

const toApprove = (page: Page) => page.getByRole('region', { name: 'Pedir aprovação', exact: true })

test('who is asked reads what waits, asks an adjustment and then says yes', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '#/arquivos/regras')
  const card = toApprove(page)
  await expect(card).toContainText('Versão 3, escrita por Dora')
  await expect(card).toContainText('Espera você')
  await expect(card).toContainText('Até lá, todos continuam vendo a versão 2.')
  await expect(page.getByRole('textbox', { name: 'Texto do arquivo' })).toHaveValue(/Quem acaba o café põe na lista\./)
  await faultless(page, problems)

  await card.getByRole('button', { name: 'Ler', exact: true }).click()
  const reading = dialog(page, 'Regras da casa')
  await expect(reading).toContainText('Quem acaba o café põe na lista.')
  await page.keyboard.press('Escape')
  await expect(reading).toHaveCount(0)

  await card.getByRole('button', { name: 'Pedir ajuste' }).click()
  const asking = dialog(page, 'Pedir ajuste')
  await asking.getByRole('textbox', { name: 'O que precisa mudar?' }).fill('Falta a garagem')
  await asking.getByRole('button', { name: 'Enviar' }).click()
  await expect(card).toContainText('Ajuste solicitado: Falta a garagem')

  await card.getByRole('button', { name: 'Aprovar' }).click()
  await expect(card).toHaveCount(0)
  await expect(page.getByText('Versão 3, aprovada')).toBeVisible()
  await press(page, 'Dispensar aprovação')
  await expect(page.getByText('Versão 3, aprovada')).toHaveCount(0)
  expect(problems).toEqual([])
})

test('a document is read on the whole screen, with letters of the size chosen', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '#/arquivos/regras')
  // The card has its own "Ler": the one of the header comes first.
  const read = () => page.getByRole('button', { name: 'Ler', exact: true }).first().click()
  await read()
  const reading = dialog(page, 'Regras da casa')
  await expect(reading).toContainText('1 min de leitura')
  const size = () => reading.getByText('Quem chega por último').evaluate((one) => Number.parseFloat(getComputedStyle(one).fontSize))
  expect(await size()).toBe(17)
  await reading.getByRole('button', { name: 'Tamanho da letra' }).click()
  await expect.poll(size).toBeCloseTo(20.4, 1)
  await faultless(page, problems)
  await reading.getByRole('button', { name: 'Fechar' }).click()
  await expect(reading).toHaveCount(0)

  // Chosen once, the size stays.
  await read()
  await expect.poll(size).toBeCloseTo(20.4, 1)
  expect(problems).toEqual([])
})

test('a document is marked to be approved from the list of files', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '#/arquivos')
  await page.getByRole('link', { name: /^Recife em 4 dias/ }).hover()
  await press(page, 'Opções de Recife em 4 dias')
  await press(page, 'Pedir aprovação')
  await page.getByRole('link', { name: /^Recife em 4 dias/ }).click()
  await expect(page.getByText('Versão 1, aprovada')).toBeVisible()
  expect(problems).toEqual([])
})

test('slides are gone through, presented by the keys with their notes, and saved', async ({ page }) => {
  // The whole way of a presentation, with a second window: longer than one test usually is.
  test.slow()
  const problems = problemsOf(page)
  await open(page, '#/arquivos/recife')
  await expect(page.getByRole('group', { name: 'Slides' }).getByRole('button')).toHaveCount(4)
  await expect(page.getByText('1 de 4', { exact: true })).toBeVisible()
  await page.getByRole('button', { name: 'Slide 1: Recife em 4 dias' }).focus()
  await page.keyboard.press('ArrowRight')
  await expect(page.getByRole('button', { name: 'Slide 2: Dia 1' })).toBeFocused()
  await expect(page.getByText('2 de 4', { exact: true })).toBeVisible()
  await expect(page.getByRole('link', { name: 'Baixar em PDF' })).toHaveAttribute('href', '/files/recife/pdf')
  await expect(page.getByRole('textbox', { name: 'Peça uma mudança neste slide' })).toBeVisible()
  await faultless(page, problems)

  await press(page, 'Apresentar')
  const show = dialog(page, 'Recife em 4 dias')
  await expect(show.getByRole('status')).toContainText('Slide 2: Dia 1. Chegada às 9:30')
  await page.keyboard.press('ArrowRight')
  await expect(show).toContainText('3 de 4')
  await page.keyboard.press('Home')
  await expect(show).toContainText('1 de 4')

  const opened = page.waitForEvent('popup')
  await page.keyboard.press('n')
  const notes = await opened
  await expect(notes.getByRole('region', { name: 'Anotações' })).toContainText('Começar pelo que o Théo mais quer ver.')
  await page.keyboard.press('PageDown')
  await expect(notes.getByRole('region', { name: 'Anotações' })).toContainText('O hotel guarda as malas até as 14:00.')
  await faultless(page, problems)

  const gone = notes.waitForEvent('close')
  await page.keyboard.press('Escape')
  await gone
  await expect(show).toHaveCount(0)
  await expect(page.getByText('2 de 4', { exact: true })).toBeVisible()
  expect(problems).toEqual([])
})

const board = (page: Page) => page.getByRole('application', { name: 'Quadro Festa da Bia' })
const piece = (page: Page, name: string) => board(page).getByRole('button', { name, exact: true })

test('a board is used by the keys alone: a note is written, carried, erased and brought back', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '#/arquivos/festa')
  await expect(piece(page, 'Nota: Quem leva o bolo?')).toBeVisible()
  await expect(board(page).getByRole('img', { name: 'Dora está aqui' })).toBeVisible()
  await faultless(page, problems)

  await board(page).focus()
  await page.keyboard.press('n')
  const words = page.getByRole('textbox', { name: 'Texto da nota' })
  await expect(words).toBeFocused()
  await words.fill('Levar copos')
  await page.keyboard.press('Control+Enter')
  const cups = piece(page, 'Nota: Levar copos')
  await expect(cups).toBeFocused()

  const left = async () => Math.round((await cups.boundingBox())!.x)
  const start = await left()
  await page.keyboard.press('Space')
  await expect(page.getByRole('status').filter({ hasText: 'Item selecionado.' })).toHaveCount(1)
  await page.keyboard.press('Shift+ArrowRight')
  await page.keyboard.press('Space')
  await expect.poll(left).toBe(start + 40)
  await page.keyboard.press('Control+z')
  await expect.poll(left).toBe(start)
  await page.keyboard.press('Control+Shift+z')
  await expect.poll(left).toBe(start + 40)

  await page.keyboard.press('Delete')
  await expect(cups).toHaveCount(0)
  await press(page, 'Desfazer')
  await expect(cups).toBeVisible()

  // What was written stays when the file is left and opened again.
  await page.getByRole('link', { name: 'Fechar' }).click()
  await page.getByRole('link', { name: /^Festa da Bia/ }).click()
  await expect(cups).toBeVisible()
  expect(problems).toEqual([])
})

test('a finger carries a note, a straight stroke becomes a line and empty room moves the board', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '#/arquivos/festa')
  const cake = piece(page, 'Nota: Quem leva o bolo?')
  const area = (await board(page).boundingBox())!
  const drag = async (from: { x: number; y: number }, by: { x: number; y: number }) => {
    await page.mouse.move(from.x, from.y)
    await page.mouse.down()
    await page.mouse.move(from.x + by.x, from.y + by.y, { steps: 6 })
    await page.mouse.up()
  }
  const middle = async () => {
    const box = (await cake.boundingBox())!
    return { x: Math.round(box.x + box.width / 2), y: Math.round(box.y + box.height / 2) }
  }
  const before = await middle()
  await drag(before, { x: 30, y: 20 })
  await expect.poll(middle).toEqual({ x: before.x + 30, y: before.y + 20 })

  const empty = { x: area.x + area.width - 200, y: area.y + area.height - 40 }
  await drag(empty, { x: -40, y: -30 })
  await expect.poll(middle).toEqual({ x: before.x - 10, y: before.y - 10 })

  await press(page, 'Traçar')
  await drag(empty, { x: 150, y: 0 })
  await expect(piece(page, 'Linha')).toHaveCount(1)
  await expect(page.getByRole('button', { name: 'Desfazer' })).toBeVisible()
  expect(problems).toEqual([])
})

test('the notes of a board become tasks, each with its bot', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '#/arquivos/festa')
  await expect(piece(page, 'Nota: Quem leva o bolo?')).toBeVisible()
  await press(page, 'Gerar tarefas')
  const turning = dialog(page, 'Gerar tarefas')
  await expect(turning.getByRole('checkbox')).toHaveCount(4)
  await faultless(page, problems)
  await turning.getByRole('checkbox', { name: /Música: lista da Bia/ }).uncheck()
  await turning.getByRole('button', { name: 'Criar tarefas' }).click()
  await expect(turning.getByRole('status')).toHaveText('3 tarefas criadas.')
  await turning.getByRole('link', { name: 'Ver as tarefas' }).click()
  // The task begins at once, so its words are on the card and on its conversation.
  await expect(page.getByRole('main').getByText('Quem leva o bolo?').first()).toBeVisible()
  expect(problems).toEqual([])
})

test('on a phone each fits the screen', async ({ page }) => {
  await page.setViewportSize(phone)
  const problems = problemsOf(page)
  await open(page, '#/arquivos/regras')
  await expect(toApprove(page)).toBeVisible()
  await faultless(page, problems)
  await page.goto('/?scene=documents#/arquivos/recife')
  await expect(heading(page, 'Recife em 4 dias')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Apresentar' })).toBeVisible()
  await faultless(page, problems)
  await page.goto('/?scene=documents#/arquivos/festa')
  await expect(piece(page, 'Nota: Quem leva o bolo?')).toBeVisible()
  await faultless(page, problems)
})
