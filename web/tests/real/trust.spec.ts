import { expect, type Page } from '@playwright/test'
import { begin, createAgent, enter, go, press, say, settled, test, type RealServer } from './server'

async function withNina(page: Page, server: RealServer): Promise<void> {
  await enter(page, server)
  await createAgent(page, 'Nina')
}

/** What the fake tool said of each use, in the last message. */
const said = (page: Page, words: string) => page.locator('article').last().getByText(words, { exact: true })

test('a yes for this request lets the same pass until it ends', async ({ page, server }) => {
  await withNina(page, server)
  await begin(page, 'use bash make ; bash make')
  const card = page.getByRole('region', { name: 'Nina solicita: executar um comando' })
  await card.getByRole('button', { name: 'Somente nesta solicitação' }).click()
  // Each use says its own words, apart from the ones before the next.
  await expect(said(page, 'yes')).toHaveCount(2)
  await settled(page, 2)

  await say(page, 'use bash make')
  // Asked again, under the first card, which only tells what was answered.
  await expect(card.last().getByRole('button', { name: 'Somente nesta solicitação' })).toBeEnabled()
})

test('a level chosen in the page of the bot holds, and a rule is kept', async ({ page, server }) => {
  await withNina(page, server)
  const files = page.getByRole('radiogroup', { name: 'Arquivos' })
  await files.getByRole('radio', { name: 'Só olha' }).check()

  await go(page, '#/configuracoes')
  const rules = page.getByRole('region', { name: 'Regras para os bots' })
  await rules.getByRole('textbox').fill('Pergunte antes de mexer nas fotos')
  await rules.getByRole('textbox').press('Enter')
  await expect(rules.getByText('Pergunte antes de mexer nas fotos')).toBeVisible()

  await begin(page, 'use write a.txt')
  await expect(said(page, 'no')).toBeVisible()
  await expect(page.getByRole('region', { name: /Nina quer/ })).toHaveCount(0)
})

test('what a bot noted is in the history, and is taken back', async ({ page, server }) => {
  await withNina(page, server)
  await begin(page, 'tool things_put {"items":[{"kind":"task","title":"comprar pão"}]}')
  await settled(page, 2)

  await go(page, '#/configuracoes')
  const noted = page.getByRole('listitem', { name: 'Anotou comprar pão' })
  await noted.getByRole('button', { name: 'Desfazer' }).click()
  // Taken back, the thing is gone, and there is nothing more to take back of it.
  await expect(page.getByRole('button', { name: 'Desfazer', exact: true })).toHaveCount(0)
})

test('a sentence becomes a routine, seen before it is kept', async ({ page, server }) => {
  await withNina(page, server)
  await go(page, '#/rotinas/nova')
  const sentence = page.getByRole('textbox', { name: 'O que você quer' })
  await sentence.fill('toda sexta me informe quanto gastei')
  await sentence.press('Enter')
  await expect(page.getByText('Toda sexta, às 18:00')).toBeVisible()
  await press(page, 'Usar')
  await expect(page.getByRole('textbox', { name: 'Nome da rotina' })).toHaveValue('Somar os gastos')
  await press(page, 'Salvar')
  await expect(page).not.toHaveURL(/rotinas\/nova/)
})
