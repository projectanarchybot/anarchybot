import { expect } from '@playwright/test'
import { problemsOf } from '../problems'
import { begin, createAgent, test } from './server'

test('a group, a folder and a flow of three steps that waits', async ({ page, server }) => {
  const problems = problemsOf(page)
  await page.goto(server.link)
  await createAgent(page, 'Nina')
  await createAgent(page, 'Ivo')

  await page.getByRole('link', { name: 'Nova conversa' }).click()
  const starting = page.getByRole('dialog', { name: 'Nova conversa' })
  await starting.getByRole('button', { name: 'Salvar como grupo' }).click()
  const naming = page.getByRole('dialog', { name: 'Salvar como grupo' })
  await naming.getByRole('textbox', { name: 'Nome' }).fill('Time do site')
  await naming.getByRole('button', { name: 'Salvar' }).click()
  await expect(starting.getByRole('button', { name: 'Time do site' })).toBeVisible()
  await page.keyboard.press('Escape')

  await begin(page, 'echo Oi.')
  const list = page.getByRole('navigation', { name: 'Conversas' })
  await list.getByRole('button', { name: 'Nova pasta' }).click()
  const folderName = page.getByRole('dialog', { name: 'Nova pasta' })
  await folderName.getByRole('textbox', { name: 'Nome' }).fill('Site')
  await folderName.getByRole('button', { name: 'Salvar' }).click()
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
  await expect(card).toContainText('3 de 3')
  await expect(card).toContainText('Espera você')
  await page.getByRole('textbox', { name: 'Acrescentar algo (opcional)' }).fill('sem pressa')
  await page.getByRole('button', { name: 'Seguir' }).click()

  await expect(page.locator('article').last()).toContainText('The person added: sem pressa')
  await expect(card).toHaveCount(0)
  expect(problems).toEqual([])
})
