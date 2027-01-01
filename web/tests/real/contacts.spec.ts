import { expect } from '@playwright/test'
import { botCard, botList, contacts, inOrder, itemOf, openMore } from '../arranged'
import { makeFolder } from '../organize'
import { problemsOf } from '../problems'
import { createAgent, enterBesideMain, test } from './server'

test('a bot is kept in a folder and muted, which the other device sees at once', async ({ page, context, server }) => {
  const problems = problemsOf(page)
  await enterBesideMain(page, server)
  await createAgent(page, 'Tobias')
  await page.evaluate(() => (location.hash = '#/conversas'))
  const other = await context.newPage()
  await other.goto(`${new URL(server.link).origin}/#/conversas`)
  await inOrder(botList(other), ['Lia', 'Nina', 'Tobias'])

  await makeFolder(page, 'Casa', contacts(page))
  // The menu is filled as it opens: the folder has to have come back from the server.
  await expect(contacts(page).getByRole('button', { name: /^Casa/ })).toBeVisible()
  await openMore(page, botList(page), 'Nina')
  await itemOf(page, 'Guardar em pasta').click()
  const moving = page.getByRole('dialog', { name: 'Guardar em' })
  await moving.getByRole('radio', { name: 'Casa' }).check()
  await moving.getByRole('button', { name: 'Salvar' }).click()
  const casa = (of: typeof page) => contacts(of).getByRole('list', { name: 'Casa' })
  await inOrder(casa(other), ['Nina'])
  await inOrder(botList(other), ['Lia', 'Tobias'])

  await openMore(page, casa(page), 'Nina')
  await itemOf(page, 'Silenciar').click()
  await page.getByRole('dialog', { name: 'Silenciar Nina' }).getByRole('button', { name: 'Silenciar' }).click()
  // The menu says what was so as it opened: it is opened again until the change has come.
  await expect(async () => {
    await other.keyboard.press('Escape')
    await openMore(other, casa(other), 'Nina')
    await expect(itemOf(other, 'Voltar a avisar')).toBeVisible({ timeout: 1000 })
  }).toPass()
  await other.keyboard.press('Escape')

  // Deleted inside its folder, it takes the folder of bots with it: the folder itself stays.
  await page.evaluate(() => (location.hash = '#/agentes'))
  await botCard(page, 'Nina').click()
  await page.getByRole('button', { name: 'Apagar' }).click()
  await page.getByRole('dialog', { name: 'Apagar Nina?' }).getByRole('button', { name: 'Apagar Nina' }).click()
  await expect(casa(other)).toHaveCount(0)
  await expect(contacts(other).getByRole('button', { name: /^Casa/ })).toBeVisible()
  await inOrder(botList(other), ['Lia', 'Tobias'])
  expect(problems).toEqual([])
})
