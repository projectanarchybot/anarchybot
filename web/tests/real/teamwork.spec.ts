import { expect, type Locator, type Page } from '@playwright/test'
import { offersOnlyToHandIn } from '../listedOnly'
import { bringIn, enter, go, press, test } from './server'

/** Makes a task and adds one more to it, ending on its panel. */
async function share(page: Page, title: string, added: string): Promise<void> {
  await go(page, '#/quadro')
  await page.getByRole('link', { name: 'Nova tarefa' }).first().click()
  const form = page.getByRole('dialog', { name: 'Nova tarefa' })
  await form.getByRole('textbox', { name: 'Nome' }).fill(title)
  await form.getByRole('button', { name: 'Salvar' }).click()
  await press(page, title)
  await press(page, 'Pressa e partes')
  await press(page, 'Adicionar pessoas ou bots')
  await press(page, added)
  await expect(page.getByRole('region', { name: 'Quem participa' })).toBeVisible()
}

/** Presses to hand in and fills the window, without sending it. */
async function fill(page: Page): Promise<Locator> {
  await press(page, 'Entregar')
  const handing = page.getByRole('dialog', { name: 'Entregar a sua parte' })
  await handing.getByRole('textbox').fill('Lista pronta')
  await handing.locator('input[type=file]').setInputFiles({ name: 'lista.txt', mimeType: 'text/plain', buffer: Buffer.from('34 nomes') })
  await expect(handing.getByText('lista.txt')).toBeVisible()
  return handing
}

test('two people share a task: one hands in a file, and who asked for it opens and approves it', async ({ page, server, browser }) => {
  await enter(page, server)
  const { bia, context } = await bringIn(page, browser)

  await share(page, 'Festa da escola', 'Bia')

  // Who was added finds the task, and hands in their part with a file.
  await go(bia, new URL(page.url()).hash)
  const handing = await fill(bia)
  await handing.getByRole('button', { name: 'Entregar' }).click()
  await expect(bia.getByText('Aguardando a análise de quem pediu')).toBeVisible()

  const delivered = page.getByRole('region', { name: 'Bia entregou' })
  const file = await delivered.getByRole('link', { name: 'Abrir' }).getAttribute('href')
  const read = await page.request.get(new URL(file ?? '', page.url()).href)
  expect(await read.text()).toBe('34 nomes')
  await delivered.getByRole('button', { name: 'Aprovar' }).click()
  await expect(delivered).toBeHidden()
  await expect(bia.getByRole('button', { name: 'Entregar' })).toBeHidden()
  await context.close()
})

test('a delivery on its way is sent once, and one that is refused keeps what was written', async ({ page, server, browser }) => {
  await enter(page, server)
  const { bia, context } = await bringIn(page, browser)
  await share(page, 'Festa da escola', 'Bia')
  const task = new URL(page.url()).hash

  // The first screen has its delivery held on the way until the test lets it go.
  const held: (() => void)[] = []
  await bia.routeWebSocket(/\/live/, (socket) => {
    const behind = socket.connectToServer()
    socket.onMessage((message) => {
      if (String(message).includes('"deliver"')) held.push(() => behind.send(message))
      else behind.send(message)
    })
  })
  await bia.reload()
  await go(bia, task)
  const other = await context.newPage()
  await other.goto(bia.url())
  const first = await fill(bia)
  const second = await fill(other)

  await first.getByRole('button', { name: 'Entregar' }).click()
  const sending = first.getByRole('button', { name: 'Enviando' })
  await expect(sending).toBeDisabled()
  await sending.click({ force: true })
  await expect(first.getByRole('textbox')).toHaveValue('Lista pronta')
  expect(held).toHaveLength(1)
  held[0]?.()
  await expect(first).toBeHidden()

  // One waits already: the server says no to the second, which loses nothing.
  await second.getByRole('button', { name: 'Entregar' }).click()
  await expect(second.getByRole('alert')).toBeVisible()
  await expect(second.getByRole('textbox')).toHaveValue('Lista pronta')
  await expect(second.getByText('lista.txt')).toBeVisible()
  await expect(second.getByRole('button', { name: 'Tentar novamente' })).toBeEnabled()
  await context.close()
})

test('who was only added to the task of another is given nothing that would be refused', async ({ page, server, browser }) => {
  await enter(page, server)
  const { bia, context } = await bringIn(page, browser)
  await share(bia, 'Mudança da Bia', 'Dono')

  await go(page, new URL(bia.url()).hash)
  await offersOnlyToHandIn(page)
  await context.close()
})
