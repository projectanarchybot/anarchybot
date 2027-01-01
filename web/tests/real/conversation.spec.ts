import { readFile } from 'node:fs/promises'
import { expect, type Page } from '@playwright/test'
import { problemsOf } from '../problems'
import { chooseIn } from '../talk'
import { composer, say, settled, talking, test, type RealServer } from './server'

test.use({ permissions: ['clipboard-read', 'clipboard-write'] })

const answers = (page: Page) => page.locator('article')
/** Windows hands the lines of the clipboard back with its own ending. */
const clipboard = (page: Page) => page.evaluate(async () => (await navigator.clipboard.readText()).replaceAll('\r\n', '\n'))
/** The conversation on screen, as it is downloaded. */
const transcript = (page: Page, server: RealServer, id = page.url().split('/').at(-1)) => page.request.get(`${new URL(server.link).origin}/transcripts/${id}`)
/** How many of what the browser keeps have a name beginning so. */
const kept = (page: Page, prefix: string) =>
  page.evaluate((begins) => Object.keys(localStorage).filter((key) => key.startsWith(begins)).length, prefix)

test('what was begun is there after a reload and in another tab, until it is sent', async ({ page, context, server }) => {
  const problems = problemsOf(page)
  await talking(page, server, 'echo oi')
  await composer(page).fill('ainda escrevendo')
  await expect.poll(() => kept(page, 'anarchy.draft.')).toBe(1)
  await page.reload()
  await expect(composer(page)).toHaveValue('ainda escrevendo')

  const other = await context.newPage()
  await other.goto(page.url())
  await expect(composer(other)).toHaveValue('ainda escrevendo')
  await composer(other).press('Enter')
  await settled(other, 4)
  await expect.poll(() => kept(other, 'anarchy.draft.')).toBe(0)
  await page.reload()
  await settled(page, 4)
  await expect(composer(page)).toHaveValue('')
  expect(problems).toEqual([])
})

test('on a phone, what was sent with the server away goes once when it is back', async ({ page, server }) => {
  await talking(page, server, 'echo oi')
  await page.setViewportSize({ width: 390, height: 844 })
  await server.stop('SIGKILL')
  await composer(page).fill('echo voltei')
  await composer(page).press('Enter')
  await expect(page.getByText('echo voltei', { exact: true })).toBeVisible()

  await server.run()
  await settled(page, 4)
  await expect(page.getByText('echo voltei', { exact: true })).toHaveCount(1)
  await expect.poll(() => kept(page, 'anarchy.unsent.')).toBe(0)
})

test('an answer is copied and linked, and the conversation is downloaded', async ({ page, context, browser, server }) => {
  await talking(page, server, 'echo Lista:\n\n- pão\n- leite')
  const answer = answers(page).nth(1)
  await chooseIn(page, answer, 'Copiar')
  await expect.poll(() => clipboard(page)).toContain('- pão\n- leite')

  await chooseIn(page, answer, 'Copiar link')
  await expect.poll(() => clipboard(page)).toMatch(/#\/conversa\/[^/]+\/[^/]+$/)
  const link = await clipboard(page)
  const other = await context.newPage()
  await other.goto(link)
  await expect(other.locator(`#message-${link.split('/').at(-1)}`)).toBeInViewport()
  await expect(other).not.toHaveURL(link)

  await page.getByRole('button', { name: 'Mais opções' }).click()
  const downloaded = page.waitForEvent('download')
  await page.getByRole('link', { name: 'Baixar conversa' }).click()
  const file = await readFile(await (await downloaded).path(), 'utf8')
  expect(file).toMatch(/^# /)
  for (const part of ['**Você**', '**Nina**', '- leite']) expect(file).toContain(part)

  expect((await transcript(page, server, 'nenhuma')).status()).toBe(404)
  const stranger = await browser.newContext()
  const address = `${new URL(server.link).origin}/transcripts/${link.split('/').at(-2)}`
  expect((await stranger.request.get(address)).ok()).toBe(false)
  await stranger.close()
})

test('a long pasted text becomes a file, and can be text again', async ({ page, server }) => {
  await talking(page, server, 'echo oi')
  const long = 'uma linha do texto\n'.repeat(500)
  await page.evaluate((text) => navigator.clipboard.writeText(text), long)
  const made = page.getByText(/virou o arquivo texto-colado\.txt/)
  // What looks at what is pasted arrives after the conversation.
  await expect(async () => {
    await composer(page).fill('')
    await composer(page).press('ControlOrMeta+v')
    await expect(made).toBeVisible({ timeout: 2000 })
  }).toPass()
  await expect(composer(page)).toHaveValue('')
  await page.getByRole('button', { name: 'Voltar a ser texto' }).click()
  await expect(made).toHaveCount(0)
  await expect(composer(page)).toHaveValue(long)

  await composer(page).fill('')
  await composer(page).press('ControlOrMeta+v')
  await expect(made).toBeVisible()
  await composer(page).fill('echo recebi')
  await composer(page).press('Enter')
  await settled(page, 4)
  // A text file is not drawn under the message: it went with it, as the download tells.
  expect(await (await transcript(page, server)).text()).toContain('texto-colado.txt')
})

test('a favourite, what is kept for later and the line of what waits are kept by the server', async ({ page, server }) => {
  const problems = problemsOf(page)
  await talking(page, server, 'echo oi')
  const answer = answers(page).nth(1)
  await chooseIn(page, answer, 'Favoritar')

  await composer(page).fill('echo depois')
  const send = page.getByRole('button', { name: 'Enviar', exact: true })
  const tomorrow = page.getByRole('button', { name: /Amanhã cedo/ })
  // What listens for the menu of the button arrives after the conversation.
  await expect(async () => {
    await send.focus()
    await page.keyboard.press('ArrowUp')
    await expect(tomorrow).toBeVisible({ timeout: 1000 })
  }).toPass()
  await tomorrow.click()
  const later = page.getByRole('button', { name: 'Cancelar: echo depois' })
  await expect(later).toBeVisible()

  await say(page, 'slow')
  await expect(page.getByRole('button', { name: 'Parar Nina' })).toBeVisible()
  // What is said while a bot is at work goes into its answer, unless it is left for after.
  for (const text of ['echo um', 'echo dois']) {
    await composer(page).fill(text)
    await page.getByRole('radio', { name: 'Depois da resposta' }).check()
    await composer(page).press('Enter')
  }
  const lines = page.getByRole('region', { name: 'Depois disto' }).getByRole('listitem')
  await expect(lines).toContainText(['echo um', 'echo dois'])
  await page.getByRole('button', { name: 'Descer: echo um' }).click()
  await expect(lines).toContainText(['echo dois', 'echo um'])
  await page.getByRole('button', { name: 'Remover: echo dois' }).click()
  await expect(lines).toHaveCount(1)

  await page.reload()
  await expect(lines).toContainText(['echo um'])
  await expect(later).toBeVisible()
  await chooseIn(page, answer, 'Remover das favoritas')
  await later.click()
  await expect(later).toHaveCount(0)
  expect(problems).toEqual([])
})
