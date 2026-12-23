import { readFile } from 'node:fs/promises'
import { expect } from '@playwright/test'
import { opensWithSources } from '../madeFile'
import { problemsOf } from '../problems'
import { begin, createAgent, enter, test } from './server'

const SHEET = {
  name: 'Pousadas em Recife',
  format: 'xlsx',
  about: 'Planilha, 1 pousada com preço',
  content: [{ table: [['Pousada', 'Preço'], ['Pousada do Sol', 370]] }],
  sources: [{ url: 'https://exemplo.example/guia', title: 'Guia' }],
}

test('a sheet a bot makes is read in the conversation and downloaded as a file of its program', async ({ page, server }) => {
  const problems = problemsOf(page)
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, `tool file_make ${JSON.stringify(SHEET)}`)

  await expect(page.getByText(SHEET.about, { exact: true })).toBeVisible()
  await opensWithSources(page, 'De onde veio: 1 site', 'Guia', 'https://exemplo.example/guia')
  const downloading = page.waitForEvent('download')
  await page.getByRole('link', { name: 'Baixar Pousadas em Recife' }).click()
  const download = await downloading
  expect(download.suggestedFilename()).toBe('Pousadas em Recife.xlsx')
  // A file of a sheet is a zip of its parts.
  expect((await readFile(await download.path())).subarray(0, 2).toString()).toBe('PK')
  expect(problems).toEqual([])
})
