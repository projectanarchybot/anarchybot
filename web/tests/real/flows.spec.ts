import { expect } from '@playwright/test'
import { makeFolder, saveGroup } from '../organize'
import { problemsOf } from '../problems'
import { begin, createAgent, test, enter, startNew, composer } from './server'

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
  await page.getByRole('radio', { name: 'Perguntar' }).check()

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

/** What the main bot is asked to use, in the words of the fake tool. */
const PROPOSAL = {
  name: 'Viagem',
  steps: [
    { bot: 'Lia', do: 'echo Comparei.', title: 'Comparar' },
    { do: 'Escolher o hotel', ways: [{ to: 3, if: 'Se couber' }, { to: 4, if: 'Se passar' }] },
    { bot: 'Lia', do: 'echo Coube.', ways: [] },
    { bot: 'Lia', do: 'echo Passou.' },
  ],
}

test('the flow a bot proposed is accepted, and the person chooses its way', async ({ page, server }) => {
  const problems = problemsOf(page)
  await page.goto(server.link)
  await page.getByRole('textbox', { name: 'Nome', exact: true }).fill('Lia')
  await page.getByRole('button', { name: 'Continuar' }).click()
  await page.getByRole('button', { name: 'Escolher depois' }).click()

  await composer(page).fill(`tool flow_propose ${JSON.stringify(PROPOSAL)}`)
  await composer(page).press('Enter')

  await page.evaluate(() => (location.hash = '#/fluxos'))
  await expect(page.getByText('Um bot propôs este fluxo')).toBeVisible()
  await page.getByRole('button', { name: 'Aceitar' }).click()
  await page.getByRole('button', { name: 'Fazer agora' }).click()
  const asking = page.getByRole('dialog', { name: 'Fazer agora' })
  await asking.getByRole('textbox', { name: 'O que você quer pedir' }).fill('Recife no feriado')
  await asking.getByRole('button', { name: 'Começar' }).click()

  const ways = page.getByRole('group', { name: 'Escolha o caminho' })
  await ways.getByRole('button', { name: 'Se passar' }).click()
  await expect(page.locator('article').last()).toContainText('Passou.')
  await expect(page.locator('article').filter({ hasText: 'Coube.' })).toHaveCount(0)
  expect(problems).toEqual([])
})
