import { expect, test, type Page } from '@playwright/test'
import { FINGER, botList, contacts, inOrder, itemOf, lineOf, moreOf, openMore, said, touch } from './arranged'
import { atDrawingHour } from './drawingDay'
import { problemsOf } from './problems'

const folderOf = (page: Page, name: string) => contacts(page).getByRole('list', { name })
const dialogOf = (page: Page, name: string) => page.getByRole('dialog', { name })

async function open(page: Page) {
  await atDrawingHour(page)
  await page.goto('/?scene=contacts#/conversas')
  await expect(moreOf(page, 'Dora')).toBeAttached()
  return { casa: folderOf(page, 'Casa'), trabalho: folderOf(page, 'Trabalho'), loose: botList(page) }
}

test('a bot is muted until its time is over, and may be heard again before', async ({ page }) => {
  const problems = problemsOf(page)
  const { casa } = await open(page)
  await openMore(page, casa, 'Dora')
  await itemOf(page, 'Silenciar').click()
  const muting = dialogOf(page, 'Silenciar Dora')
  await expect(muting.getByRole('radio', { name: 'Hoje' })).toBeChecked()
  await expect(muting).toContainText('Solicitações de aprovação continuam chegando.')
  await muting.getByRole('radio', { name: '1 hora' }).check()
  await expect(lineOf(casa, 'Dora')).not.toContainText('Silenciado')
  await muting.getByRole('button', { name: 'Silenciar' }).click()
  await expect(muting).toHaveCount(0)
  // Beside the hour, a cut bell, said to who cannot see it.
  await expect(lineOf(casa, 'Dora')).toContainText('Silenciado')
  await openMore(page, casa, 'Dora')
  await expect(itemOf(page, 'Silenciar')).toHaveCount(0)
  await expect(itemOf(page, 'Voltar a avisar')).toBeVisible()
  await page.keyboard.press('Escape')

  // An hour later the notices are back by themselves.
  await page.clock.setFixedTime(new Date('2026-12-22T10:42:00-03:00'))
  await openMore(page, casa, 'Dora')
  await itemOf(page, 'Silenciar').click()
  await muting.getByRole('radio', { name: 'Sempre' }).check()
  await muting.getByRole('button', { name: 'Silenciar' }).click()
  await openMore(page, casa, 'Dora')
  await itemOf(page, 'Voltar a avisar').click()
  await said(page, 'Dora: avisos de volta')
  await openMore(page, casa, 'Dora')
  await expect(itemOf(page, 'Silenciar')).toBeVisible()
  expect(problems).toEqual([])
})

test('a shut folder says what waits in it, and stays shut on this device', async ({ page }) => {
  const problems = problemsOf(page)
  const { trabalho } = await open(page)
  await inOrder(trabalho, ['Ivo', 'Rui'])
  await contacts(page).getByRole('button', { name: 'Trabalho 2' }).click()
  await expect(trabalho).toHaveCount(0)
  const shut = contacts(page).getByRole('button', { name: /^Trabalho.*1.*espera você/ })
  await expect(shut).toHaveAttribute('aria-expanded', 'false')
  await page.reload()
  await expect(shut).toHaveAttribute('aria-expanded', 'false')
  expect(problems).toEqual([])
})

test('the keyboard alone moves a bot between folders and out of them', async ({ page }) => {
  const problems = problemsOf(page)
  const { casa, trabalho, loose } = await open(page)
  await inOrder(loose, ['Lia'])

  await lineOf(trabalho, 'Rui').focus()
  await page.keyboard.press('Shift+F10')
  await itemOf(page, 'Guardar em pasta').focus()
  await page.keyboard.press('Enter')
  const moving = dialogOf(page, 'Guardar em')
  await moving.getByRole('radio', { name: 'Trabalho' }).focus()
  await page.keyboard.press('ArrowUp')
  await expect(moving.getByRole('radio', { name: 'Casa' })).toBeChecked()
  await page.keyboard.press('Enter')
  await inOrder(casa, ['Dora', 'Tobias', 'Rui'])
  await said(page, 'Rui: na pasta Casa')

  await openMore(page, casa, 'Rui')
  await itemOf(page, 'Guardar em pasta').click()
  await moving.getByRole('radio', { name: 'Nenhuma pasta' }).check()
  await moving.getByRole('button', { name: 'Salvar' }).click()
  await inOrder(loose, ['Lia', 'Rui'])
  await inOrder(casa, ['Dora', 'Tobias'])
  expect(problems).toEqual([])
})

test('a bot is dragged into a folder, among its bots and out of every one', async ({ page }) => {
  const problems = problemsOf(page)
  const { casa, trabalho, loose } = await open(page)

  await lineOf(casa, 'Dora').dragTo(contacts(page).getByRole('button', { name: 'Trabalho 2' }))
  await inOrder(trabalho, ['Dora', 'Ivo', 'Rui'])
  await lineOf(trabalho, 'Rui').dragTo(lineOf(trabalho, 'Dora'), { targetPosition: { x: 40, y: 6 } })
  await inOrder(trabalho, ['Rui', 'Dora', 'Ivo'])
  await lineOf(trabalho, 'Ivo').dragTo(lineOf(casa, 'Tobias'), { targetPosition: { x: 40, y: 40 } })
  await inOrder(casa, ['Tobias', 'Ivo'])
  await lineOf(casa, 'Ivo').dragTo(lineOf(loose, 'Lia'), { targetPosition: { x: 40, y: 40 } })
  await inOrder(loose, ['Lia', 'Ivo'])
  await inOrder(casa, ['Tobias'])
  expect(problems).toEqual([])
})

test.describe('with a finger', () => {
  test.use(FINGER)

  test('holding a bot takes it to another folder', async ({ page }) => {
    const problems = problemsOf(page)
    const { casa, trabalho } = await open(page)
    await touch(page, lineOf(casa, 'Tobias'))
    await itemOf(page, 'Guardar em pasta').tap()
    const moving = dialogOf(page, 'Guardar em')
    await moving.getByRole('radio', { name: 'Trabalho' }).check()
    await moving.getByRole('button', { name: 'Salvar' }).tap()
    await inOrder(trabalho, ['Tobias', 'Ivo', 'Rui'])
    await expect(page).toHaveURL(/#\/conversas$/)
    expect(problems).toEqual([])
  })
})

test('an @ calls a bot with or without accents, and Enter opens its conversation', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  await page.getByRole('button', { name: 'Buscar' }).click()
  const field = page.getByRole('combobox', { name: 'Buscar nas conversas' })
  const found = page.getByRole('option')
  await field.fill('@ív')
  await expect(found).toHaveCount(1)
  await expect(found).toContainText('Conversar com Ivo')
  await field.fill('@dó')
  await expect(found).toContainText(['Conversar com Dora'])
  await field.fill('@zeca')
  await expect(page.getByRole('dialog').getByRole('status')).toHaveText('Nenhum bot com esse nome.')
  await field.fill('@do')
  // With a filter kept under the call, Enter is still the first line's, and only it shows so.
  await page.getByRole('radio', { name: /^Não lidas/ }).check()
  await expect(found).toContainText(['Conversar com Dora', 'Resumo do e-mail'])
  await expect(found.first()).toHaveAttribute('aria-selected', 'true')
  await expect(found.last()).toHaveAttribute('aria-selected', 'false')
  await expect(found.last().locator('.icon')).toBeHidden()
  await field.press('Enter')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(page).toHaveURL(/#\/conversa\/compras$/)
  expect(problems).toEqual([])
})

test('what is left to read is listed until it is read, and so is what is pinned', async ({ page }) => {
  const problems = problemsOf(page)
  const { casa } = await open(page)
  await page.getByRole('button', { name: 'Buscar' }).click()
  const found = page.getByRole('option')
  await page.getByRole('radio', { name: 'Fixadas' }).check()
  await expect(page.getByRole('dialog').getByRole('status')).toHaveText('Nada fixado.')
  await page.getByRole('radio', { name: 'Não lidas, 2' }).check()
  await expect(found).toContainText(['Resumo do e-mail', 'Hotéis em Recife'])
  await found.first().click()
  await expect(page).toHaveURL(/#\/conversa\/email$/)

  await page.getByRole('button', { name: 'Buscar' }).click()
  await page.getByRole('radio', { name: 'Não lidas, 1' }).check()
  await found.click()
  await page.getByRole('button', { name: 'Buscar' }).click()
  await page.getByRole('radio', { name: 'Não lidas', exact: true }).check()
  await expect(page.getByRole('dialog').getByRole('status')).toHaveText('Nada por ler.')
  await page.keyboard.press('Escape')

  await openMore(page, casa, 'Tobias')
  await itemOf(page, 'Fixar no topo').click()
  await page.getByRole('button', { name: 'Buscar' }).click()
  await page.getByRole('radio', { name: 'Fixadas' }).check()
  await expect(found).toContainText(['Contas em dia'])
  expect(problems).toEqual([])
})
