import { expect, type Page } from '@playwright/test'
import { opensWithSources } from '../madeFile'
import { problemsOf } from '../problems'
import { begin, createAgent, enter, test, type RealServer } from './server'

const call = (name: string, input: unknown) => `tool ${name} ${JSON.stringify(input)}`

/** Comes in and makes a bot that may open pages of the internet, without which it watches nothing. */
async function withBot(page: Page, server: RealServer) {
  await enter(page, server)
  await createAgent(page, 'Nina', { web: true })
}

test('a watch a bot proposes begins after the yes and is kept', async ({ page, server }) => {
  const problems = problemsOf(page)
  await withBot(page, server)
  await begin(page, call('watch_start', { name: 'Notícias de jardinagem', kind: 'news', task: 'echo Nada.', detail: 'Até três por dia' }))
  await page.getByRole('button', { name: 'Autorizar' }).click()

  await page.evaluate(() => (location.hash = '#/rotinas'))
  const kept = page.getByRole('region', { name: 'Monitoramento' })
  await expect(kept.getByRole('listitem')).toContainText('Até três por dia')
  await page.reload()
  await expect(page.getByRole('switch', { name: 'Ativar Notícias de jardinagem' })).toBeChecked()
  expect(problems).toEqual([])
})

test('a report of a research is under the answer, opens and tells where it came from', async ({ page, server }) => {
  const problems = problemsOf(page)
  await withBot(page, server)
  const report = {
    title: 'Pousadas em Recife',
    summary: '1 pousada com preço',
    sources: [{ url: 'https://exemplo.example/guia', title: 'Guia' }],
    columns: ['Pousada', 'Preço'],
    rows: [{ cells: ['Pousada do Sol', 'R$ 370'], source: 1 }],
  }
  await begin(page, `all ${call('research_begin', { question: 'Pousadas em Recife' })} && ${call('report_deliver', report)}`)

  await opensWithSources(page, 'De onde veio: 1 site', 'Guia', 'https://exemplo.example/guia')
  expect(problems).toEqual([])
})
