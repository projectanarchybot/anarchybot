import { expect } from '@playwright/test'
import { problemsOf } from '../problems'
import { begin, createAgent, enter, test } from './server'

const call = (name: string, input: unknown) => `tool ${name} ${JSON.stringify(input)}`

test('a watch a bot proposes begins after the yes and is kept', async ({ page, server }) => {
  const problems = problemsOf(page)
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, call('watch_start', { name: 'Notícias de jardinagem', kind: 'news', task: 'echo Nada.', detail: 'Até três por dia' }))
  await page.getByRole('button', { name: 'Autorizar' }).click()

  await page.evaluate(() => (location.hash = '#/rotinas'))
  const kept = page.getByRole('region', { name: 'De olho' })
  await expect(kept.getByRole('listitem')).toContainText('Até três por dia')
  await page.reload()
  await expect(page.getByRole('switch', { name: 'Ligar Notícias de jardinagem' })).toBeChecked()
  expect(problems).toEqual([])
})

test('a report of a research is under the answer, opens and tells where it came from', async ({ page, server }) => {
  const problems = problemsOf(page)
  await enter(page, server)
  await createAgent(page, 'Nina')
  const report = {
    title: 'Pousadas em Recife',
    summary: '1 pousada com preço',
    sources: [{ url: 'https://exemplo.example/guia', title: 'Guia' }],
    columns: ['Pousada', 'Preço'],
    rows: [{ cells: ['Pousada do Sol', 'R$ 370'], source: 1 }],
  }
  await begin(page, `all ${call('research_begin', { question: 'Pousadas em Recife' })} && ${call('report_deliver', report)}`)

  await page.getByRole('button', { name: 'Abrir', exact: true }).click()
  const opened = page.getByRole('dialog', { name: 'Pousadas em Recife' })
  await expect(opened.getByRole('cell', { name: 'Pousada do Sol' })).toBeVisible()
  await opened.getByRole('button', { name: 'Fechar' }).click()
  await page.getByRole('button', { name: 'De onde veio: 1 site' }).click()
  await expect(page.getByRole('link', { name: 'Guia' })).toHaveAttribute('href', 'https://exemplo.example/guia')
  expect(problems).toEqual([])
})
