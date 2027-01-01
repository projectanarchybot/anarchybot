import { expect } from '@playwright/test'
import { bringIn, enter, go, press, test } from './server'

test('two people share a task: one hands in a file, and who asked for it opens and approves it', async ({ page, server, browser }) => {
  await enter(page, server)
  const { bia, context } = await bringIn(page, browser)

  await go(page, '#/quadro')
  await page.getByRole('link', { name: 'Nova tarefa' }).first().click()
  const form = page.getByRole('dialog', { name: 'Nova tarefa' })
  await form.getByRole('textbox', { name: 'Nome' }).fill('Festa da escola')
  await form.getByRole('button', { name: 'Salvar' }).click()
  await press(page, 'Festa da escola')
  await press(page, 'Pressa e partes')
  await press(page, 'Adicionar pessoas ou bots')
  await press(page, 'Bia')
  await expect(page.getByRole('region', { name: 'Quem participa' })).toBeVisible()

  // Who was added finds the task, and hands in their part with a file.
  await go(bia, new URL(page.url()).hash)
  await press(bia, 'Entregar')
  const handing = bia.getByRole('dialog', { name: 'Entregar a sua parte' })
  await handing.getByRole('textbox').fill('Lista pronta')
  await handing.locator('input[type=file]').setInputFiles({ name: 'lista.txt', mimeType: 'text/plain', buffer: Buffer.from('34 nomes') })
  await expect(handing.getByText('lista.txt')).toBeVisible()
  await handing.getByRole('button', { name: 'Entregar' }).click()
  await expect(bia.getByText('Aguardando a análise de quem pediu')).toBeVisible()

  const delivered = page.getByRole('region', { name: 'Bia entregou' })
  const file = await delivered.getByRole('link', { name: 'Abrir' }).getAttribute('href')
  const read = await page.request.get(file ?? '')
  expect(await read.text()).toBe('34 nomes')
  await delivered.getByRole('button', { name: 'Aprovar' }).click()
  await expect(delivered).toBeHidden()
  await expect(bia.getByRole('button', { name: 'Entregar' })).toBeHidden()
  await context.close()
})
