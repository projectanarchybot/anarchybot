import { expect, type Page } from '@playwright/test'
import { problemsOf } from '../problems'
import { putReady } from '../readyThings'
import { createAgent, enter, go, test } from './server'

const offered = (page: Page) => page.getByRole('main').getByRole('button', { name: /^Pôr / })

/** Removes what was just put, from the page it opened on. */
async function remove(page: Page): Promise<void> {
  // An automation keeps it in the menu of what sets it off.
  if (page.url().includes('#/automacoes/')) await page.getByRole('button', { name: 'Mais sobre Quando' }).click()
  await page.getByRole('button', { name: /^Apagar/ }).click()
  await page.getByRole('dialog').getByRole('button', { name: /^Apagar/ }).click()
  await expect(page.getByRole('dialog')).toHaveCount(0)
}

test('every ready thing is read, accepted and removed', async ({ page, server }) => {
  test.setTimeout(120_000)
  const problems = problemsOf(page)
  await enter(page, server)
  await createAgent(page, 'Vera')
  await go(page, '#/prontos')
  await expect(page.getByRole('heading', { name: 'Casa e compras' })).toBeVisible()
  await expect(offered(page).nth(20)).toBeVisible()
  const things = await offered(page).count()

  for (let at = 0; at < things; at++) {
    // What was just removed may still lead back to its own list, once the server answers.
    await expect(async () => {
      await go(page, '#/prontos')
      await expect(offered(page)).toHaveCount(things, { timeout: 1000 })
    }).toPass()
    await offered(page).nth(at).click()
    const dialog = page.getByRole('dialog')
    await putReady(dialog, 'Vera')
    await expect(page).toHaveURL(/#\/(agentes|rotinas|fluxos|automacoes)\//)
    await expect(dialog).toHaveCount(0)
    await remove(page)
  }
  expect(problems).toEqual([])
})

test('what the person has is told apart, and an app not linked does not keep a thing out', async ({ page, server }) => {
  const problems = problemsOf(page)
  await enter(page, server)
  await createAgent(page, 'Vera')
  await go(page, '#/prontos')
  await page.getByRole('button', { name: 'Pôr Contas do mês' }).click()
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText('Precisa do app E-mail, que ainda não está ligado.')
  await putReady(dialog, 'Vera')
  await expect(page.getByRole('textbox', { name: 'Nome' })).toHaveValue('Tobias')
  await go(page, '#/prontos')
  await expect(page.getByRole('main').getByRole('listitem').filter({ hasText: 'Contas do mês' })).toContainText('Você já tem')
  await expect(page.getByRole('button', { name: 'Pôr Contas do mês' })).toHaveCount(0)
  expect(problems).toEqual([])
})
