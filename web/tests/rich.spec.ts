/** Richer answers: drawings, formulas, tables that are taken away, pictures, sound, many files at once and another conversation as context. */
import { expect, test, type Page } from '@playwright/test'
import { readFile } from 'node:fs/promises'
import { Server, showCart, workspace } from './imitated'
import { photographed } from './photos'
import { say } from './steer'

const ANSWER = `O caminho da conta:

\`\`\`mermaid
flowchart TD
  A[Chegou a conta] --> B{Passou do limite?}
  B -->|sim| C(Avisar a Marina)
  B -->|não| D[Guardar]
\`\`\`

A média é \\(\\bar{x} = \\frac{a+b}{2}\\), e o total:

$$
\\sum_{i=1}^{12} c_i = 3\\,480
$$

| Mês | Conta | Nota |
|---|---|---|
| Julho | R$ 290,00 | =em dia |
| Agosto | R$ 310,00 | paga; no prazo |

\`\`\`mermaid
pie title Não lido
  "a" : 1
\`\`\``

const RECORDING = 'recado.mp3'

/** A picture of one colour, as the server would hand it. */
const PICTURE = `<svg xmlns="http://www.w3.org/2000/svg" width="480" height="270"><rect width="480" height="270" fill="#8aa"/></svg>`

async function answered(page: Page, others = [{ id: 'c2', title: 'Viagem de julho', agentIds: ['nina'], latest: 'Segunda' }]): Promise<Server> {
  await page.route('**/files/picture', (route) => route.fulfill({ contentType: 'image/svg+xml', body: PICTURE }))
  const server = await Server.on(page)
  // By its address, as a phone shows the list first.
  await page.goto('/#/conversa/c1')
  await server.welcome({ ...workspace, conversations: [...workspace.conversations, ...others] })
  await showCart(server, page)
  server.tell({ type: 'message', conversationId: 'c1', message: { id: 'r1', agentId: 'nina', at: Date.now(), text: ANSWER } })
  const made = { message: 'r1', detail: 'Imagem de exemplo.com', sources: [{ url: 'https://exemplo.com/foto', title: 'exemplo.com' }] }
  server.tell({
    type: 'attachments',
    conversationId: 'c1',
    attachments: [
      { id: 'picture', name: 'Farol.png', bytes: 4_000, kind: 'image', made },
      { id: 'sound', name: RECORDING, bytes: 9_000, kind: 'other', made: { ...made, detail: 'Áudio', sources: [] } },
    ],
  })
  await expect(page.getByText('O caminho da conta:')).toBeVisible()
  return server
}

const answer = (page: Page) => page.locator('article').last()

test('a block of a drawing is drawn, its text a touch away, and one not read stays text', async ({ page }) => {
  await answered(page)
  const drawn = answer(page).getByRole('group', { name: 'Diagrama' })
  await expect(drawn).toHaveCount(1)
  await expect(drawn.getByText('Avisar a Marina')).toBeVisible()
  await expect(answer(page).locator('pre')).toContainText('pie title Não lido')
  await answer(page).getByRole('button', { name: 'Ver texto' }).click()
  await expect(drawn).toHaveCount(0)
  await expect(answer(page).locator('pre').first()).toContainText('B -->|sim| C(Avisar a Marina)')
  await answer(page).getByRole('button', { name: 'Ver desenho' }).click()
  await expect(drawn).toHaveCount(1)
})

test('formulas are drawn by the browser as formulas', async ({ page }) => {
  await answered(page)
  await expect(answer(page).locator('math mfrac')).toHaveCount(1)
  await expect(answer(page).locator('math munderover')).toHaveCount(1)
})

test('a table is downloaded and copied with nothing a sheet would run', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write'])
  await answered(page)
  const save = answer(page).getByRole('button', { name: 'Baixar', exact: true })
  const [file] = await Promise.all([page.waitForEvent('download'), save.click()])
  expect(file.suggestedFilename()).toMatch(/\.csv$/)
  const written = await readFile(await file.path(), 'utf8')
  expect(written).toContain(`"'=em dia"`)
  expect(written).toContain('"paga; no prazo"')
  await save.locator('..').getByRole('button', { name: 'Copiar' }).click()
  // Writing to the clipboard ends after the click does.
  await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toContain("Julho\tR$ 290,00\t'=em dia")
})

test('a recording plays in the message and many files are saved at once', async ({ page }) => {
  await answered(page)
  await expect(page.getByLabel(`Áudio ${RECORDING}`)).toHaveAttribute('src', '/files/sound')
  await expect(answer(page).getByRole('link', { name: 'Baixar todos' })).toHaveAttribute('href', '/files-of/c1/r1')
})

/** The list of the other conversations, opened from the "+" of the field. */
async function choosing(page: Page) {
  await page.getByRole('button', { name: 'Anexar arquivo' }).click()
  await page.getByText('Outra conversa', { exact: true }).click()
  return page.getByRole('dialog', { name: 'Outra conversa' })
}

test('with no other conversation, the list says so', async ({ page }) => {
  await answered(page, [])
  await expect((await choosing(page)).getByText('Você ainda não tem outra conversa.')).toBeVisible()
})

test('another conversation is chosen in "+" and goes with the message by its id', async ({ page }) => {
  const server = await answered(page)
  const picker = await choosing(page)
  // The one that is open is not offered to itself.
  await expect(picker.getByRole('button', { name: /Carrinho vazio/ })).toHaveCount(0)
  await picker.getByRole('button', { name: /Viagem de julho/ }).click()
  await picker.getByRole('button', { name: 'Usar nesta mensagem' }).click()
  await say(page, '@Nina compare')
  const { message } = await server.reply('send')
  expect(message.uses).toEqual([{ kind: 'conversation', id: 'c2', name: 'Viagem de julho' }])
})

photographed('richer answers', '113-answer', async (page) => {
  await answered(page)
  await expect(answer(page).getByRole('group', { name: 'Diagrama' })).toBeVisible()
  await expect(answer(page).locator('math').first()).toBeVisible()
})

photographed('another conversation chosen', '113-context', async (page) => {
  await answered(page)
  const picker = await choosing(page)
  await expect(picker.getByText('Viagem de julho')).toBeVisible()
  // The sheet of a phone still slides up when its words are already there.
  await picker.evaluate((sheet) => Promise.all(sheet.getAnimations().map(({ finished }) => finished)))
})

photographed('the drawing, the formulas and the table', '113-drawing', async (page) => {
  await answered(page)
  await answer(page).getByRole('group', { name: 'Diagrama' }).evaluate((drawn) => drawn.scrollIntoView({ block: 'start' }))
  await expect(answer(page).locator('math munderover')).toBeInViewport()
})
