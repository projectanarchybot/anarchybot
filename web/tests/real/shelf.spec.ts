import { expect } from '@playwright/test'
import { enter, go, press, test } from './server'

test('a sheet brought to the files is changed, kept in a folder and still there after loading again', async ({ page, server }) => {
  await enter(page, server)
  await go(page, '#/arquivos')
  await press(page, 'Criar pasta')
  const naming = page.getByRole('dialog', { name: 'Criar pasta' })
  await naming.getByRole('textbox').fill('Viagem')
  await naming.getByRole('button', { name: 'Salvar' }).click()
  await expect(page.getByRole('heading', { name: 'Viagem', exact: true })).toBeVisible()

  await page.locator('input[type=file]').setInputFiles({ name: 'precos.csv', mimeType: 'text/csv', buffer: Buffer.from('Pousada;Preço\nAurora;640\n') })
  await page.getByRole('link', { name: /^precos/ }).click()
  await page.getByRole('gridcell', { name: '640', exact: true }).click()
  const value = page.getByRole('textbox', { name: 'Valor da célula' })
  await value.fill('655')
  await value.press('Enter')
  await expect(page.getByRole('gridcell', { name: '655', exact: true })).toBeVisible()

  await page.reload()
  await expect(page.getByRole('gridcell', { name: '655', exact: true })).toBeVisible()
  await expect(page.getByRole('button', { name: /^Viagem 1$/ })).toBeVisible()
})

test('a big file goes in pieces and is listed once it is whole', async ({ page, server }) => {
  await enter(page, server)
  await go(page, '#/arquivos')
  const bytes = Buffer.alloc(9 * 1024 * 1024, 1)
  await page.locator('input[type=file]').setInputFiles({ name: 'grande.bin', mimeType: 'application/octet-stream', buffer: bytes })
  await expect(page.getByRole('link', { name: /^grande/ })).toBeVisible()
})
