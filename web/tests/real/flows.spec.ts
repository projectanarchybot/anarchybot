import { expect, type Page } from '@playwright/test'
import { makeFolder, saveGroup } from '../organize'
import { problemsOf } from '../problems'
import { begin, createAgent, test, enter, startNew, composer, meetAssistant, settled } from './server'

/** Runs the flow on screen with what is asked of it. */
async function runNow(page: Page, request: string) {
  await page.getByRole('button', { name: 'Executar agora' }).click()
  const asking = page.getByRole('dialog', { name: 'Executar agora' })
  await asking.getByRole('textbox', { name: 'O que você quer pedir' }).fill(request)
  await asking.getByRole('button', { name: 'Começar' }).click()
}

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
  // An answer that came after the next subject would make this one the latest again.
  await settled(page, 2)
  // Touching the bot opens its latest subject; the one before it is in the list, and can be kept.
  await begin(page, 'echo Outra.')
  const list = page.getByRole('navigation', { name: 'Conversas' })
  await makeFolder(page, 'Site', list)
  const folder = list.getByRole('button', { name: /^Site/ })
  await expect(folder).toBeVisible()
  // The list moves while the answers arrive, and what is dragged may then be let go of.
  await expect(async () => {
    // The row of the bot may still name it too, until what was said last arrives.
    await list.getByRole('link', { name: 'echo Oi.', exact: true }).dragTo(folder, { timeout: 3000 })
    await expect(folder).toContainText('1', { timeout: 3000 })
  }).toPass()

  await page.evaluate(() => (location.hash = '#/fluxos/novo'))
  await page.getByRole('textbox', { name: 'Nome do fluxo' }).fill('Publicar')
  await page.getByRole('textbox', { name: 'O que fazer no passo 1' }).fill('echo Feito.')
  for (const step of [2, 3]) {
    await page.getByRole('button', { name: 'Mais um passo' }).click()
    await page.getByRole('textbox', { name: `O que fazer no passo ${step}` }).fill('recite')
  }
  await page.getByRole('radio', { name: 'Perguntar', exact: true }).check()

  await runNow(page, 'Publique a correção')

  const card = page.getByRole('region', { name: 'Publicar' })
  await expect(card.locator('[aria-current="step"]')).toContainText('Aprovar')
  await expect(card).toContainText('Espera você')
  await page.getByRole('textbox', { name: 'Adicionar algo (opcional)' }).fill('sem pressa')
  await page.getByRole('button', { name: 'Seguir' }).click()

  // A line break of the answer has no space in the text of the page.
  await expect(page.locator('article').last()).toContainText(/The person added:\s*sem pressa/)
  await expect(card).toHaveCount(0)
  expect(problems).toEqual([])
})

test('two steps run at once, and the one they lead to receives both', async ({ page, server }) => {
  const problems = problemsOf(page)
  await enter(page, server)
  await createAgent(page, 'Nina')
  await createAgent(page, 'Ivo')

  await page.evaluate(() => (location.hash = '#/fluxos/novo'))
  await page.getByRole('textbox', { name: 'Nome do fluxo' }).fill('Festa')
  await page.getByRole('textbox', { name: 'O que fazer no passo 1' }).fill('echo Sábado.')
  for (const [step, task] of [[2, 'echo Salão livre.'], [3, 'recite']] as const) {
    await page.getByRole('button', { name: 'Mais um passo' }).click()
    await page.getByRole('textbox', { name: `O que fazer no passo ${step}` }).fill(task)
  }
  const path = page.getByRole('region', { name: 'Caminho' })
  await path.getByRole('button', { name: /Salão livre/ }).click()
  await page.getByRole('button', { name: 'Mais um ao mesmo tempo' }).click()
  await page.getByRole('textbox', { name: 'O que fazer no passo 3' }).fill('echo Bolo pronto.')
  await page.getByRole('combobox', { name: 'Bot do passo 3' }).selectOption({ label: 'Ivo' })
  await expect(path.getByText('Ao mesmo tempo', { exact: true })).toBeVisible()

  await runNow(page, 'Monte a festa')

  const last = page.locator('article').last()
  await expect(last).toContainText('Salão livre')
  await expect(last).toContainText('Bolo pronto')
  await expect(page.getByRole('region', { name: 'Festa' })).toHaveCount(0)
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
  await meetAssistant(page, server)

  await composer(page).fill(`tool flow_propose ${JSON.stringify(PROPOSAL)}`)
  await composer(page).press('Enter')

  await page.evaluate(() => (location.hash = '#/fluxos'))
  await expect(page.getByText('Um bot propôs este fluxo')).toBeVisible()
  await page.getByRole('button', { name: 'Aceitar' }).click()
  await runNow(page, 'Recife no feriado')

  const ways = page.getByRole('group', { name: 'Escolha o caminho' })
  await ways.getByRole('button', { name: 'Se passar' }).click()
  await expect(page.locator('article').last()).toContainText('Passou.')
  await expect(page.locator('article').filter({ hasText: 'Coube.' })).toHaveCount(0)
  expect(problems).toEqual([])
})
