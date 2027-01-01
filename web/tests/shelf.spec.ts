import AxeBuilder from '@axe-core/playwright'
import { expect, test, type Page } from '@playwright/test'
import { atDrawingHour } from './drawingDay'
import { dialog, heading, press } from './named'
import { servePictures } from './pictures'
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

  await press(page, 'Google Drive Conectar')
  await expect(dialog(page, 'Conectar o Google Drive')).toContainText('Nada é enviado para fora.')
  await dialog(page, 'Conectar o Google Drive').getByRole('button', { name: 'Fechar' }).click()
  expect(problems).toEqual([])
})

const menu = async (page: Page, name: string, choice: string) => {
  await press(page, `Opções de ${name}`)
  await press(page, choice)
}

test('what was opened lately and the favourites are at the top, and a favourite is taken off', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  await page.getByRole('radio', { name: 'Recentes' }).check()
  await expect(file(page, 'Passagens.pdf')).toContainText('Você, ontem')
  await page.getByRole('radio', { name: 'Favoritos' }).check()
  await expect(page.getByRole('button', { name: /^Viagem 6 arquivos/ })).toBeVisible()
  await page.getByRole('listitem').filter({ hasText: 'Roteiro de três dias.md' }).getByRole('button', { name: 'Remover dos favoritos' }).click()
  await expect(file(page, 'Roteiro de três dias.md')).toHaveCount(0)
  await page.getByRole('button', { name: /^Viagem 6 arquivos/ }).click()
  await expect(heading(page, 'Viagem')).toBeVisible()
  await expect(page.getByRole('radio', { name: 'Tudo' })).toBeChecked()
  expect(problems).toEqual([])
})

test('who sees a folder and who changes it is said on its menu', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  await menu(page, 'Viagem', 'Quem vê e quem edita')
  const sharing = dialog(page, 'Viagem')
  await expect(sharing).toContainText('Dono')
  await sharing.getByRole('button', { name: 'Bia: Edita' }).click()
  await press(page, 'Só vê')
  await press(page, 'Adicionar alguém')
  await press(page, 'Théo')
  await sharing.getByRole('button', { name: 'Salvar' }).click()
  await expect(sharing).toHaveCount(0)

  await menu(page, 'Viagem', 'Quem vê e quem edita')
  await expect(sharing.getByRole('button', { name: 'Bia: Só vê' })).toBeVisible()
  await expect(sharing.getByRole('button', { name: 'Théo: Só vê' })).toBeVisible()
  expect(problems).toEqual([])
})

test('a link is turned off, and made again only when asked to be copied', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write'])
  const problems = problemsOf(page)
  await open(page)
  await menu(page, 'Passagens', 'Enviar por link')
  const link = dialog(page, 'Link do arquivo')
  await expect(link).toContainText('Aberto 2 vezes')
  await link.getByRole('button', { name: 'Desativar' }).click()
  await expect(link.getByRole('button', { name: 'Desativar' })).toHaveCount(0)
  await link.getByRole('switch', { name: /Pedir uma senha/ }).click()
  await link.getByLabel('Senha', { exact: true }).fill('um segredo')
  await link.getByRole('button', { name: 'Copiar link' }).click()
  await expect(link).toContainText('Ainda não foi aberto')
  expect(await page.evaluate(() => navigator.clipboard.readText())).toContain('https://casa.exemplo.com/p/')
  expect(problems).toEqual([])
})

test('a picture takes the whole screen, goes to the next one, and the way back closes it', async ({ page }) => {
  await servePictures(page)
  const problems = problemsOf(page)
  await open(page, '#/arquivos/convite')
  await press(page, 'Ver Convite do jantar em tela cheia')
  const viewer = page.getByRole('dialog')
  await expect(viewer).toContainText('1 de 2')
  // Small tiles as drawn, however wide the screen and however few the pictures.
  const tile = await viewer.getByRole('button', { name: 'Convite do jantar' }).boundingBox()
  expect(tile?.width).toBeLessThanOrEqual(72)
  await page.keyboard.press('ArrowRight')
  await expect(viewer).toContainText('2 de 2')
  await viewer.getByRole('button', { name: 'Convite do jantar' }).click()
  await expect(viewer).toContainText('1 de 2')
  // Brought near, the whole picture is asked for, and the arrows move along it.
  const whole = page.waitForRequest((request) => request.url().endsWith('/files/convite'))
  await page.keyboard.press('+')
  await whole
  await page.keyboard.press('ArrowRight')
  await expect(viewer).toContainText('1 de 2')
  await page.goBack()
  await expect(viewer).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Ver Convite do jantar em tela cheia' })).toBeVisible()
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
