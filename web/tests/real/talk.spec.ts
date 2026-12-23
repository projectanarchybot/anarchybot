import { expect, type Page } from '@playwright/test'
import { itemOf, openMore, botList, lineOf } from '../arranged'
import { problemsOf } from '../problems'
import { chooseIn } from '../talk'
import { begin, composer, createAgent, enter, say, settled, test, type RealServer } from './server'

const answers = (page: Page) => page.locator('article')
const title = (page: Page) => page.getByRole('heading', { level: 1 })

/** A conversation with Nina, whose first message is `request`, once its answer is whole. */
async function talking(page: Page, server: RealServer, request: string) {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, request)
  await settled(page, 2)
}

test('a yes is sent once, a piece is quoted, and the conversation is named by its subject', async ({ page, server }) => {
  const problems = problemsOf(page)
  await talking(page, server, 'echo Marco o dentista na terça, retitle, às 10:30?')
  await expect(title(page)).toHaveText('Assunto retitulado')
  const asked = answers(page).nth(1)

  await chooseIn(page, asked, 'Reagir com 👍')
  await settled(page, 4)
  await expect(answers(page).nth(2)).toContainText('sim')

  await chooseIn(page, asked, 'Responder a esta')
  await say(page, 'echo certo')
  await settled(page, 6)
  await expect(answers(page).nth(5)).toContainText('Replying to this part of what Nina wrote')
  expect(problems).toEqual([])
})

test('a side subject comes back, and the suggestion is written but not sent', async ({ page, server }) => {
  const problems = problemsOf(page)
  await talking(page, server, 'echo Passeios em Olinda')
  const first = page.url()

  await chooseIn(page, answers(page).nth(1), 'Levar para outra conversa')
  await expect(page).not.toHaveURL(first)
  // The first message of a new conversation is told along with what was brought to it, which the
  // fake tool does not read a command in.
  await say(page, 'bom dia')
  await settled(page, 3)
  await say(page, 'echo 3 passeios escolhidos\n<next>Reserve o mais barato</next>')
  await settled(page, 5)
  await page.getByRole('button', { name: 'Usar a sugestão: Reserve o mais barato' }).click()
  await expect(composer(page)).toHaveValue('Reserve o mais barato')
  await composer(page).fill('')

  await chooseIn(page, answers(page).nth(4), 'Voltar com isto')
  await expect(page).toHaveURL(first)
  await expect(page.getByText('3 passeios escolhidos')).toBeVisible()
  await expect(page.getByRole('link', { name: 'Ver', exact: true })).toBeVisible()
  expect(problems).toEqual([])
})

test('a table with thirty columns stays readable on a phone', async ({ page, server }) => {
  const problems = problemsOf(page)
  const cells = (text: (column: number) => string) => `| ${Array.from({ length: 30 }, (_, column) => text(column)).join(' | ')} |`
  const table = [cells((column) => `c${column}`), cells(() => '---'), cells((column) => `v${column}`)].join('\n')
  await talking(page, server, `echo Segue:\n\n${table}`)

  await page.setViewportSize({ width: 390, height: 844 })
  await expect(page.getByRole('heading', { name: 'v0' })).toBeVisible()
  await expect(answers(page).nth(1).getByText('v29')).toBeVisible()
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0)
  expect(problems).toEqual([])
})

test('the bot is stopped by sending, and a conversation is marked as not read', async ({ page, server }) => {
  const problems = problemsOf(page)
  await enter(page, server)
  // The first bot of a person is the main one, which has nothing to be marked by.
  await createAgent(page, 'Lia')
  await createAgent(page, 'Nina')
  await page.evaluate(() => (location.hash = '#/conversas'))
  await lineOf(botList(page), 'Nina').click()
  await say(page, 'slow')
  await expect(answers(page).last()).toContainText('...')

  await composer(page).fill('echo só o hotel')
  await page.getByRole('button', { name: 'Parar e mandar este' }).click()
  await settled(page, 4)
  await expect(answers(page).last()).toContainText('só o hotel')

  await page.evaluate(() => (location.hash = '#/conversas'))
  await openMore(page, botList(page), 'Nina')
  await itemOf(page, 'Marcar como não lida').click()
  await expect(lineOf(botList(page), 'Nina')).toContainText('Não lida')
  await page.reload()
  await expect(lineOf(botList(page), 'Nina')).toContainText('Não lida')
  expect(problems).toEqual([])
})
