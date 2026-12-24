import AxeBuilder from '@axe-core/playwright'
import { expect, test, type Page } from '@playwright/test'
import { atDrawingHour } from './drawingDay'
import { dialog, heading, press } from './named'
import { problemsOf } from './problems'

async function open(page: Page, address = '#/arquivos') {
  await atDrawingHour(page)
  await page.goto(`/?scene=things${address}`)
}

const file = (page: Page, name: string) => page.getByRole('link', { name: new RegExp(`^${name}`) })
const folder = (page: Page, name: string) => page.getByRole('button', { name: new RegExp(`^${name} \\d+$`) })

test('a folder is opened, a sheet at the side is changed cell by cell and the change taken back', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  await folder(page, 'Viagem').click()
  await expect(heading(page, 'Viagem')).toBeVisible()
  await expect(file(page, 'Passagens')).toContainText('PDF, 2 páginas, ontem')
  await expect(file(page, 'Convite do jantar')).toContainText('Imagem, feita por Dora')
  await file(page, 'Pousadas em Recife').click()
  await expect(page.getByText('Salvo agora, por você')).toBeVisible()

  const price = page.getByRole('gridcell', { name: '640', exact: true })
  await price.click()
  const value = page.getByRole('textbox', { name: 'Valor da célula' })
  await expect(value).toHaveValue('640')
  await value.fill('655')
  await value.press('Enter')
  await expect(page.getByRole('gridcell', { name: '655', exact: true })).toBeVisible()

  await press(page, 'Versões')
  await expect(dialog(page, 'Versões')).toContainText('B3: 640 → 655')
  await dialog(page, 'Versões').getByRole('button', { name: 'Desfazer a última' }).click()
  await expect(page.getByRole('gridcell', { name: '640', exact: true })).toBeVisible()

  await page.getByRole('textbox', { name: 'Peça uma mudança nesta planilha' }).fill('some os preços')
  await press(page, 'Enviar')
  await expect(page.getByText('Enviado.')).toBeVisible()
  await page.getByRole('link', { name: 'Fechar' }).click()
  await expect(page.getByRole('grid')).toHaveCount(0)
  expect(problems).toEqual([])
})

test('folders are made, a file is moved and found, and a text is written', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  await press(page, 'Criar pasta')
  await dialog(page, 'Criar pasta').getByRole('textbox').fill('Festa')
  await dialog(page, 'Criar pasta').getByRole('button', { name: 'Salvar' }).click()
  await expect(heading(page, 'Festa')).toBeVisible()
  await expect(page.getByText('Nenhum arquivo aqui.')).toBeVisible()

  await folder(page, 'Todos').click()
  await file(page, 'O que levar').hover()
  await press(page, 'Opções de O que levar')
  await press(page, 'Mover para Festa')
  await expect(folder(page, 'Festa')).toContainText('1')

  await page.getByRole('searchbox', { name: 'Buscar um arquivo' }).fill('roteiro')
  await file(page, 'Roteiro de três dias').click()
  const text = page.getByRole('textbox', { name: 'Texto do arquivo' })
  await text.fill('Dia 1: praia.')
  await press(page, 'Salvar')
  await expect(page.getByRole('button', { name: 'Salvar' })).toHaveCount(0)
  await expect(text).toHaveValue('Dia 1: praia.')
  // The same box as under a sheet asks the bot of the file.
  await page.getByRole('textbox', { name: 'Peça uma mudança neste texto' }).fill('ponha o dia 2')
  await press(page, 'Enviar')
  await expect(page.getByText('Enviado.')).toBeVisible()

  await press(page, 'Google Drive Ligar')
  await expect(dialog(page, 'Ligar o Google Drive')).toContainText('Nada é enviado para fora.')
  await dialog(page, 'Ligar o Google Drive').getByRole('button', { name: 'Fechar' }).click()
  expect(problems).toEqual([])
})

for (const size of [undefined, { width: 390, height: 844 }]) {
  test(`no fault a machine can find in the files${size ? ' on a phone' : ''}`, async ({ page }) => {
    if (size) await page.setViewportSize(size)
    await open(page, '#/arquivos/pousadas')
    await expect(page.getByRole('grid')).toBeVisible()
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([])
  })
}
