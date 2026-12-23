import { expect, type Page } from '@playwright/test'
import { begin, createAgent, enter, say, test } from './server'

const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()
const said = (page: Page, text: string) => page.getByText(text, { exact: true })
const go = (page: Page, hash: string) => page.evaluate((to) => (location.hash = to), hash)

test('what a bot was told is seen, corrected and forgotten, a file is kept, and a talk without memory leaves nothing', async ({ page, server }) => {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, 'tool propose_memory {"text":"Mora em Recife","about":"home","from":"told"}')
  await expect(page.locator('article').last()).toContainText('ok:')

  await go(page, '#/sobre')
  await press(page, 'Pode')
  await expect(page.getByRole('heading', { name: 'Casa' })).toBeVisible()
  await press(page, 'Corrigir ou esquecer: Mora em Recife')
  await press(page, 'Corrigir')
  const dialog = page.getByRole('dialog', { name: 'Corrigir' })
  await dialog.getByRole('textbox', { name: 'Frase' }).fill('Mora em Olinda')
  await dialog.getByRole('button', { name: 'Salvar' }).click()
  await expect(page.getByText(/^Antes: Mora em Recife, até /)).toBeVisible()
  await press(page, 'Corrigir ou esquecer: Mora em Olinda')
  await press(page, 'Esquecer')
  await expect(said(page, 'Mora em Olinda')).toHaveCount(0)
  await press(page, 'Desfazer')
  await expect(said(page, 'Mora em Olinda')).toBeVisible()

  await page.getByRole('radio', { name: 'Documentos' }).check()
  await page.locator('input[type=file]').setInputFiles({ name: 'contrato.txt', mimeType: 'text/plain', buffer: Buffer.from('Vence no dia 5.') })
  const href = await page.getByRole('link', { name: /contrato/ }).getAttribute('href')
  const opened = await page.request.get(new URL(href ?? '', server.link).href)
  expect(await opened.text()).toBe('Vence no dia 5.')

  await page.getByRole('radio', { name: 'O que sabem' }).check()
  await press(page, 'Começar uma')
  await say(page, 'echo Segredo.')
  await expect(page.locator('article').last()).toContainText('Segredo.')
  await press(page, 'Encerrar')
  await expect(page).toHaveURL(/#\/conversas/)
  await expect(said(page, 'echo Segredo.')).toHaveCount(0)
})
