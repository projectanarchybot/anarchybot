import { expect } from '@playwright/test'
import { begin, createAgent, enter, go, press, test } from './server'

test('a page is made by a bot, ticked, changed in one block and brought back', async ({ page, server }) => {
  await enter(page, server)
  await createAgent(page, 'Nina')
  const blocks = [
    { kind: 'checklist', title: 'Falta fazer', items: [{ text: 'Comprar café' }] },
    { kind: 'table', title: 'Dias', columns: ['Dia', 'Onde'], rows: [['Sábado', 'Praia']] },
  ]
  await begin(page, `tool page_make ${JSON.stringify({ title: 'Semana', blocks })}`)

  await go(page, '#/paginas')
  await expect(page.getByRole('heading', { name: 'Semana', exact: true })).toBeVisible()
  const line = page.getByRole('checkbox', { name: 'Comprar café' })
  await line.check()
  await page.reload()
  await expect(line).toBeChecked()

  await press(page, 'Mudar aqui: Dias')
  const asked = page.getByRole('dialog', { name: 'Mudar aqui' })
  const table = { kind: 'table', title: 'Dias', columns: ['Dia', 'Onde'], rows: [['Sábado', 'Museu']] }
  const id = (await page.getByRole('main').getByRole('link', { name: /Semana/ }).getAttribute('href'))!.split('/')[2]
  await asked.getByRole('textbox', { name: 'O que mudar' }).fill(`tool page_change ${JSON.stringify({ id, block: 2, to: table })}`)
  await asked.getByRole('button', { name: 'Enviar' }).click()

  await go(page, `#/paginas/${id}`)
  await expect(page.getByRole('cell', { name: 'Museu' })).toBeVisible()
  await press(page, 'Mais')
  await press(page, 'Voltar à versão de antes')
  await expect(page.getByRole('cell', { name: 'Praia' })).toBeVisible()

  await press(page, 'Compartilhar')
  await expect(page.getByText('O programa só está neste computador, então não há link para outras pessoas.')).toBeVisible()
})
