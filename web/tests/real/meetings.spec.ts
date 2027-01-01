import { expect } from '@playwright/test'
import { problemsOf } from '../problems'
import { begin, enterBesideMain, go, press, say, settled, test } from './server'

test('a meeting in writing ends in a record, and a confirmed task is on the board', async ({ page, server }) => {
  const problems = problemsOf(page)
  await enterBesideMain(page, server)
  await begin(page, 'Bom dia')
  await settled(page, 2)
  await say(page, '@Lia e @Nina, digam algo')
  await settled(page, 5)

  await page.getByRole('link', { name: 'Começar uma reunião' }).click()
  await expect(page.getByText(/montou com o que ficou aberto/)).toBeVisible()
  // The fake tool does what the topic says, as a bot would note what was agreed.
  await press(page, 'Adicionar um assunto')
  const dialog = page.getByRole('dialog', { name: 'Assunto' })
  await dialog.getByRole('textbox', { name: 'Sobre o quê' }).fill('tool meeting_note {"kind":"task","text":"Pedir café"}')
  await dialog.getByRole('combobox', { name: 'De quem' }).selectOption({ label: 'Nina' })
  await press(page, 'Salvar')
  await press(page, 'Começar agora')

  const record = page.getByRole('region', { name: /, 1 min$/ })
  await record.getByRole('button', { name: 'Adicionar 1 ao Quadro' }).click()
  const offered = record.getByRole('button', { name: /no Quadro$/ })
  await expect(offered).toHaveCount(0)
  await page.reload()
  await expect(record).toContainText('no Quadro')
  await expect(offered).toHaveCount(0)
  await go(page, '#/quadro')
  await expect(page.getByRole('main').getByText('Pedir café')).toBeVisible()
  expect(problems).toEqual([])
})
