import { expect } from '@playwright/test'
import { itemOf } from '../arranged'
import { problemsOf } from '../problems'
import { begin, createAgent, enter, test } from './server'

test('a paused bot answers after, and a hidden one comes back', async ({ page, server }) => {
  const problems = problemsOf(page)
  await enter(page, server)
  // The first bot of a person is the main one, which is never hidden.
  await createAgent(page, 'Lia')
  await createAgent(page, 'Nina')
  // The page of a bot has no contacts: the menu of the bots is with them.
  await page.evaluate(() => (location.hash = '#/conversas'))
  const more = page.getByRole('button', { name: 'Mais sobre seus bots' })

  await more.click()
  await itemOf(page, 'Pausar').click()
  await page.getByRole('dialog', { name: 'Pausar quem?' }).getByRole('button', { name: 'Pausar', exact: true }).click()
  await begin(page, 'echo Voltei.')
  await expect(page.locator('article')).toHaveCount(1)

  await more.click()
  await itemOf(page, 'Retomar todos').click()
  await expect(page.locator('article').last()).toContainText('Voltei.')

  await page.evaluate(() => (location.hash = '#/agentes'))
  await page.getByRole('link', { name: /Nina/ }).first().click()
  await page.getByRole('button', { name: 'Mais', exact: true }).click()
  await itemOf(page, 'Esconder da lista').click()
  await page.evaluate(() => (location.hash = '#/conversas'))
  await expect(page.getByText('1 bot escondido')).toBeVisible()
  await page.getByRole('button', { name: /^Mostrar: / }).click()
  await expect(page.getByText('1 bot escondido')).toHaveCount(0)
  expect(problems).toEqual([])
})
