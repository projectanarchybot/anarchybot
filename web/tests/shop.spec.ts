/** The store over the demo: looking, finding, linking, saying who uses it and unlinking. */

import AxeBuilder from '@axe-core/playwright'
import { expect, test, type Page } from '@playwright/test'
import { atDrawingHour } from './drawingDay'
import { problemsOf } from './problems'
import { card, dialog } from './regions'

const open = async (page: Page, path = '', scene = 'still') => {
  await atDrawingHour(page)
  await page.goto(`/?scene=${scene}#/prontos${path}`)
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
}

const accessible = async (page: Page, only?: string) => {
  const scan = new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
  expect((await (only ? scan.include(only) : scan).analyze()).violations).toEqual([])
}
// The store behind a dialog, with all its cards, takes seconds to scan and is scanned by its own tests.
const dialogAccessible = (page: Page) => accessible(page, 'dialog[open]')

const search = (page: Page) => page.getByRole('searchbox', { name: 'Buscar na loja' })
// A linked one is read as linked before its name.
const tile = (page: Page, name: string) => page.getByRole('main').getByRole('button').filter({ has: page.getByText(name, { exact: true }) }).first()

test('the front has the week, what is linked, what is from Brazil, services and bots', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '', 'store')
  await expect(card(page, 'Destaque da semana').getByRole('heading', { level: 2 })).toBeVisible()
  const main = page.getByRole('main')
  for (const name of ['Ligados', 'Do Brasil', 'Serviços', 'Bots']) await expect(main.getByRole('heading', { level: 2, name, exact: true })).toBeVisible()
  await expect(tile(page, 'Mercado Pago')).toContainText('Ligado')
  await expect(tile(page, 'Todoist')).toContainText('Entrar')
  await accessible(page)
  await main.getByRole('link', { name: 'Ver tudo: Serviços' }).click()
  await expect(page).toHaveURL(/#\/prontos\/servicos$/)
  await expect(page.getByRole('radio', { name: 'Todos' })).toBeChecked()
  await accessible(page)
  expect(problems).toEqual([])
})

test('one search finds services and ready things, and says when there is nothing', async ({ page }) => {
  await open(page)
  await search(page).fill('pix')
  await expect(tile(page, 'AbacatePay')).toBeVisible()
  await expect(page.getByRole('status').filter({ hasText: /resultado/ })).toBeAttached()
  await search(page).fill('nada disto aqui')
  await expect(page.getByText('Nada com esse nome.')).toBeVisible()
})

for (const width of [1440, 390])
  test(`the whole list is as tall before it is drawn as it is after, at ${width}`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 })
    await open(page, '/servicos')
    const heading = page.getByRole('main').getByRole('heading', { level: 2, name: 'Tarefas e notas' })
    const [told, drawn] = await heading.evaluate((title) => {
      const all = title.closest('section')?.parentElement
      if (!all) throw new Error('the list was not found')
      const told = all.offsetHeight
      for (const section of all.querySelectorAll('section')) section.style.contentVisibility = 'visible'
      return [told, all.offsetHeight]
    })
    expect(Math.abs(drawn - told)).toBeLessThanOrEqual(2)
  })

test('a service is linked, given to a bot and unlinked, from the keyboard', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '/servicos')
  await tile(page, 'Notion').press('Enter')
  const notion = dialog(page, 'Notion')
  await expect(notion).toContainText('Oficial, do próprio Notion')
  await expect(notion.getByRole('radio', { name: 'Só minha' })).toBeChecked()
  await dialogAccessible(page)

  const opened = page.waitForEvent('popup')
  await notion.getByRole('button', { name: 'Ligar', exact: true }).click()
  await (await opened).close()
  await notion.getByRole('textbox', { name: /Cole o endereço/ }).fill('http://127.0.0.1:4317/oauth/return?code=1&state=2')
  await notion.getByRole('button', { name: 'Concluir' }).click()
  await expect(notion).toContainText('Ligado, só sua')

  await notion.getByRole('combobox', { name: 'O que Nina pode fazer' }).selectOption({ label: 'Só lê' })
  await notion.getByRole('button', { name: 'Salvar' }).click()
  await expect(notion).toHaveCount(0)
  await tile(page, 'Notion').click()
  await expect(notion.getByRole('combobox', { name: 'O que Nina pode fazer' })).toHaveValue('reads')
  await dialogAccessible(page)
  await notion.getByRole('button', { name: 'Desligar' }).click()
  await expect(tile(page, 'Notion')).not.toContainText('Ligado')
  expect(problems).toEqual([])
})

test('a request opens a conversation with the words typed and not sent', async ({ page }) => {
  await open(page, '/servicos', 'store')
  await tile(page, 'Notion').click()
  await dialog(page, 'Notion').getByRole('button', { name: 'Ache a receita que salvei no Notion' }).click()
  await expect(dialog(page, 'Nova conversa').getByRole('textbox', { name: 'O que você precisa' })).toHaveValue('Ache a receita que salvei no Notion')
})

test('an entry that ended says so and is entered again', async ({ page }) => {
  await open(page, '/servicos', 'store')
  await tile(page, 'Todoist').click()
  const todoist = dialog(page, 'Todoist')
  await expect(todoist).toContainText('Precisa entrar de novo')
  await expect(todoist).toContainText('O Todoist encerrou a sua entrada.')
  await dialogAccessible(page)
  await todoist.getByRole('button', { name: 'Entrar de novo' }).click()
  await expect(todoist).toContainText('Termine de entrar no Todoist')
})

test('a service that only takes programs it knows says so and can be added by hand', async ({ page }) => {
  await open(page, '/servicos')
  await tile(page, 'Figma').click()
  const figma = dialog(page, 'Figma')
  await figma.getByRole('button', { name: 'Ligar', exact: true }).click()
  await expect(figma.getByRole('alert')).toContainText('só aceita programas que já conhece')
  await figma.getByRole('button', { name: 'Adicionar o seu' }).click()
  await expect(dialog(page, 'Adicionar o seu').getByRole('textbox', { name: 'Endereço' })).toHaveValue(/figma/)
})

test('who only reads sees the store without touching it', async ({ page }) => {
  await open(page, '', 'viewer')
  await expect(page.getByRole('button', { name: /^Pôr / })).toHaveCount(0)
  await tile(page, 'Notion').click()
  await expect(dialog(page, 'Notion').getByRole('button', { name: 'Ligar', exact: true })).toHaveCount(0)
})

test('on a phone the store and a service are read whole', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await open(page, '', 'store')
  await accessible(page)
  await tile(page, 'Notion').click()
  await expect(dialog(page, 'Notion')).toContainText('Quem pode usar')
  await accessible(page)
})
