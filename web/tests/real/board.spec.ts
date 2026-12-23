import { expect, type Page } from '@playwright/test'
import { createAgent, enter, test } from './server'

const column = (page: Page, name: string) => page.getByRole('region', { name, exact: true })
const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()

test('a task is made, given to a bot, answered on its card and finished', async ({ page, server }) => {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await page.evaluate(() => (location.hash = '#/quadro'))

  await page.getByRole('link', { name: 'Nova tarefa' }).first().click()
  const form = page.getByRole('dialog', { name: 'Nova tarefa' })
  // What the fake tool is asked to do: something it has to ask the person for.
  await form.getByRole('textbox', { name: 'Nome' }).fill('use mystery x')
  await form.getByRole('combobox', { name: 'Quem faz' }).selectOption({ label: 'Nina' })
  await form.getByRole('button', { name: 'Salvar' }).click()

  await press(page, 'use mystery x')
  await press(page, 'Começar')
  const waiting = column(page, 'Espera você').getByRole('article')
  await waiting.getByRole('button', { name: /^(Ver|Responder)$/ }).click()
  await waiting.getByRole('button', { name: /^(Autorizar|Enviar|Seguir)$/ }).click()

  await expect(column(page, 'Pronto').getByRole('article').filter({ hasText: 'use mystery x' })).toBeVisible()
})
