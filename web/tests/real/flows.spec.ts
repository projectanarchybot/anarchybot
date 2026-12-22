import { expect } from '@playwright/test'
import { makeFolder, saveGroup } from '../organize'
import { problemsOf } from '../problems'
import { begin, createAgent, test, enter, startNew } from './server'

test('a group, a folder and a flow of three steps that waits', async ({ page, server }) => {
  const problems = problemsOf(page)
  await enter(page, server)
  await createAgent(page, 'Nina')
  await createAgent(page, 'Ivo')

  await startNew(page)
  const starting = page.getByRole('dialog', { name: 'Nova conversa' })
  await saveGroup(page, 'Time do site')
  await expect(starting.getByRole('button', { name: 'Time do site' })).toBeVisible()
  await page.keyboard.press('Escape')

  await begin(page, 'echo Oi.')
  // Touching the bot opens its latest subject; the one before it is in the list, and can be kept.
  await begin(page, 'echo Outra.')
  const list = page.getByRole('navigation', { name: 'Conversas' })
  await makeFolder(page, 'Site', list)
  // The folder pushes the conversation down as it arrives.
  await expect(list.getByRole('button', { name: /^Site/ })).toBeVisible()
  await list.getByRole('link', { name: 'echo Oi.' }).dragTo(list.getByRole('button', { name: /^Site/ }))
  await expect(list.getByRole('button', { name: /^Site/ })).toContainText('1')

  await page.evaluate(() => (location.hash = '#/fluxos/novo'))
  await page.getByRole('textbox', { name: 'Nome do fluxo' }).fill('Publicar')
  await page.getByRole('textbox', { name: 'O que fazer no passo 1' }).fill('echo Feito.')
  for (const step of [2, 3]) {
    await page.getByRole('button', { name: 'Mais um passo' }).click()
    await page.getByRole('textbox', { name: `O que fazer no passo ${step}` }).fill('recite')
  }
  await page.getByRole('switch', { name: 'Esperar você antes do passo 3' }).check()

  await page.getByRole('button', { name: 'Fazer agora' }).click()
  const asking = page.getByRole('dialog', { name: 'Fazer agora' })
  await asking.getByRole('textbox', { name: 'O que você quer pedir' }).fill('Publique a correção')
  await asking.getByRole('button', { name: 'Começar' }).click()

  const card = page.getByRole('region', { name: 'Publicar' })
  await expect(card.locator('[aria-current="step"]')).toContainText('Aprovar')
  await expect(card).toContainText('Espera você')
  await page.getByRole('textbox', { name: 'Acrescentar algo (opcional)' }).fill('sem pressa')
  await page.getByRole('button', { name: 'Seguir' }).click()

  // A line break of the answer has no space in the text of the page.
  await expect(page.locator('article').last()).toContainText(/The person added:\s*sem pressa/)
  await expect(card).toHaveCount(0)
  expect(problems).toEqual([])
})
