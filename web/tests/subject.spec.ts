import { expect, test, type Locator, type Page } from '@playwright/test'
import { nameButton } from './conversationMenu'
import { photographed } from './photos'
import { servePictures } from './pictures'
import { faultless, problemsOf } from './problems'
import { messageOf } from './talk'

const phone = { width: 390, height: 844 }

async function open(page: Page) {
  await servePictures(page)
  await page.goto('/?scene=subject#/conversa/passeio')
  await expect(page.locator('article').first()).toBeVisible()
}

const press = (page: Page, name: string | RegExp) => page.getByRole('button', { name }).click()

async function saidMenu(page: Page, id: string, item: string) {
  const message = messageOf(page, id)
  await message.hover()
  await message.getByRole('button', { name: 'Opções do que você disse' }).click()
  await page.getByRole('button', { name: item, exact: true }).click()
}

for (const size of [undefined, phone]) {
  test(`a vote is answered, taken back, and a new one opened${size ? ' on a phone' : ''}`, async ({ page }) => {
    const problems = problemsOf(page)
    if (size) await page.setViewportSize(size)
    await open(page)
    const vote = page.getByRole('region', { name: 'Que horas saímos?' })
    await expect(vote).toContainText('Bia e Carla: 7:00.')
    const later = vote.getByRole('button', { name: /^9:00/ })
    await later.press('Enter')
    await expect(later).toHaveAttribute('aria-pressed', 'true')
    await expect(later).toContainText('1 voto')
    await later.press('Enter')
    await expect(later).toHaveAttribute('aria-pressed', 'false')

    await press(page, 'Anexar arquivo')
    await press(page, 'Enquete')
    const dialog = page.getByRole('dialog', { name: 'Nova enquete' })
    await dialog.getByRole('textbox', { name: 'Pergunta' }).fill('Onde almoçar?')
    await dialog.getByRole('textbox', { name: 'Opções, uma por linha' }).fill('Praia')
    await dialog.getByRole('button', { name: 'Abrir' }).click()
    await expect(dialog.getByRole('alert')).toHaveText('Escreva de duas a dez opções diferentes.')
    await dialog.getByRole('textbox', { name: 'Opções, uma por linha' }).fill('Praia\nSerra')
    await faultless(page, problems)
    await dialog.getByRole('button', { name: 'Abrir' }).click()
    await expect(dialog).toHaveCount(0)
    await expect(page.getByRole('region', { name: 'Onde almoçar?' }).getByRole('button')).toHaveCount(2)
    await faultless(page, problems)
  })
}

/** A sheet slides up on a phone: a picture waits for it to be in place. */
const settled = (dialog: Locator) => dialog.evaluate((sheet) => Promise.all(sheet.getAnimations().map(({ finished }) => finished)))

async function writeNotes(page: Page, notes: Locator, text: string) {
  await notes.getByRole('button', { name: 'Mudar' }).click()
  const dialog = page.getByRole('dialog', { name: 'Notas' })
  await dialog.getByRole('textbox', { name: 'Uma nota por linha' }).fill(text)
  await dialog.getByRole('button', { name: 'Salvar' }).click()
  await expect(dialog).toHaveCount(0)
}

async function markPhoto(page: Page) {
  await saidMenu(page, 'p3', 'Comentar na foto')
  const dialog = page.getByRole('dialog', { name: 'Comentar na foto' })
  await dialog.getByRole('button', { name: 'Pôr um alfinete' }).click()
  return dialog
}

async function openNotes(page: Page) {
  await page.goto('/?scene=inside#/conversa/dentista')
  await nameButton(page).click()
  await press(page, page.viewportSize()!.width < 820 ? 'Detalhes' : 'Detalhes de Nina')
  return page.getByRole('region', { name: 'Notas' })
}

async function changeText(page: Page) {
  await page.goto('/?scene=things#/arquivos/levar')
  const content = page.getByRole('textbox', { name: 'Texto do arquivo' })
  await expect(content).toBeVisible()
  const before = await content.inputValue()
  await content.fill(`${before.replace('jantar', 'almoço')}\nProtetor solar`)
  await press(page, 'Salvar')
  await press(page, 'Ver mudanças')
  return { content, before, dialog: page.getByRole('dialog', { name: /O que levar/ }) }
}

async function openSummary(page: Page) {
  await press(page, 'Anexar arquivo')
  await press(page, /^Espaço da conversa/)
  await press(page, 'Resumo da conversa')
  return page.getByRole('dialog', { name: 'Resumo da conversa' })
}

test('points of a photo are moved by the arrows and sent with a cut of each', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  const dialog = await markPhoto(page)
  const pin = dialog.getByRole('button', { name: /^Alfinete 1,/ })
  await pin.press('Shift+ArrowLeft')
  await expect(pin).toHaveAccessibleName('Alfinete 1, a 40% da esquerda e 50% do alto')
  await dialog.getByRole('textbox', { name: 'Comentário 1' }).fill('Um sofá menor aqui')
  await faultless(page, problems)
  await dialog.getByRole('button', { name: 'Mandar 1 comentário' }).click()
  await expect(dialog).toHaveCount(0)
  await expect(page.locator('article').filter({ hasText: '1. (40% da esquerda, 50% do alto) Um sofá menor aqui' })).toBeVisible()
  expect(problems).toEqual([])
})

test('the page a bot left is pictured under its answer', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  await expect(messageOf(page, 'p2').getByRole('img', { name: 'Última tela' })).toBeVisible()
  await faultless(page, problems)
})

test('the notes of a subject are read and changed in the details', async ({ page }) => {
  const problems = problemsOf(page)
  const notes = await openNotes(page)
  await expect(notes).toContainText('Os bots desta conversa leem e completam.')
  await writeNotes(page, notes, 'Levar o exame\nChegar antes')
  await expect(notes.getByRole('listitem')).toHaveText(['Levar o exame', 'Chegar antes'])
  await faultless(page, problems)
})

test('the latest change of a text is seen line by line and put back', async ({ page }) => {
  const problems = problemsOf(page)
  const { content, before, dialog } = await changeText(page)
  await expect(dialog.getByRole('listitem').filter({ hasText: 'Protetor solar' })).toContainText('Entrou:')
  await faultless(page, problems)
  await dialog.getByRole('button', { name: 'Voltar como era' }).click()
  await expect(dialog).toHaveCount(0)
  await expect(content).toHaveValue(before)
})

test('the summary of a long conversation is read and corrected', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  let dialog = await openSummary(page)
  await expect(dialog).toContainText('no lugar das 312 mensagens antigas')
  await dialog.getByRole('textbox', { name: 'Resumo' }).fill('O passeio passou para domingo.')
  await faultless(page, problems)
  await dialog.getByRole('button', { name: 'Salvar' }).click()
  await expect(page.getByRole('dialog')).toHaveCount(0)
  dialog = await openSummary(page)
  await expect(dialog.getByRole('textbox', { name: 'Resumo' })).toHaveValue('O passeio passou para domingo.')
  expect(problems).toEqual([])
})

photographed('a vote under an answer', 'f369', async (page) => {
  await open(page)
  await page.getByRole('region', { name: 'Que horas saímos?' }).scrollIntoViewIfNeeded()
})
photographed('a point marked on a photo', 'f375', async (page) => {
  await open(page)
  const dialog = await markPhoto(page)
  await dialog.getByRole('textbox', { name: 'Comentário 1' }).fill('Um sofá menor aqui')
  await settled(dialog)
})
photographed('the page a bot left', 'f438', async (page) => {
  await open(page)
  await messageOf(page, 'p2').getByRole('img', { name: 'Última tela' }).scrollIntoViewIfNeeded()
})
photographed('what changed in a text', 'f439', async (page) => {
  const { dialog } = await changeText(page)
  await expect(dialog.getByRole('listitem').first()).toBeVisible()
  await settled(dialog)
})
photographed('the summary of a conversation', 'f440', async (page) => {
  await open(page)
  const dialog = await openSummary(page)
  await expect(dialog).toBeVisible()
  await settled(dialog)
})
photographed('the notes of a subject', 'f442', async (page) => {
  const notes = await openNotes(page)
  await writeNotes(page, notes, 'Levar a carteirinha\nBia só pode depois das 14:00')
  await notes.scrollIntoViewIfNeeded()
})
