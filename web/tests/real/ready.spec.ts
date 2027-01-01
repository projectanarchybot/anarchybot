import { expect, type Page } from '@playwright/test'
import { problemsOf } from '../problems'
import { putReady } from '../readyThings'
import { createAgent, enter, go, test } from './server'

const offered = (page: Page) => page.getByRole('main').getByRole('button', { name: /^Adicionar / })

/** Removes what was just put, from the page it opened on. */
async function remove(page: Page): Promise<void> {
  const opened = page.url()
  // An automation keeps it in the menu of what sets it off.
  if (page.url().includes('#/automacoes/')) await page.getByRole('button', { name: 'Mais sobre Quando' }).click()
  await page.getByRole('button', { name: /^Apagar/ }).click()
  await page.getByRole('dialog').getByRole('button', { name: /^Apagar/ }).click()
  await expect(page.getByRole('dialog')).toHaveCount(0)
  // It leads back to its own list once the server answers. Led back late, the page would leave the
  // store under the next click.
  await expect(page).not.toHaveURL(opened)
}

test('every ready thing is read, accepted and removed', async ({ page, server }) => {
  test.setTimeout(120_000)
  const problems = problemsOf(page)
  await enter(page, server)
  await createAgent(page, 'Vera')
  let read = 0
  // The store shows them in two of its parts: the bots, and the routines and flows.
  for (const part of ['#/prontos/bots', '#/prontos/rotinas']) {
    await go(page, part)
    await expect(offered(page).first()).toBeVisible()
    const things = await offered(page).count()
    read += things

    for (let at = 0; at < things; at++) {
      await go(page, part)
      await expect(offered(page)).toHaveCount(things)
      await offered(page).nth(at).click()
      const dialog = page.getByRole('dialog')
      await putReady(dialog, 'Vera')
      await expect(page).toHaveURL(/#\/(agentes|rotinas|fluxos|automacoes)\//)
      await expect(dialog).toHaveCount(0)
      await remove(page)
    }
  }
  expect(read).toBeGreaterThan(20)
  expect(problems).toEqual([])
})

test('what the person has is told apart, and an app not linked does not keep a thing out', async ({ page, server }) => {
  const problems = problemsOf(page)
  await enter(page, server)
  await createAgent(page, 'Vera')
  await go(page, '#/prontos/bots')
  await page.getByRole('button', { name: 'Adicionar Contas do mês' }).click()
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText('Precisa do app E-mail, que ainda não está conectado.')
  await putReady(dialog, 'Vera')
  await expect(page.getByRole('textbox', { name: 'Nome' })).toHaveValue('Tobias')
  await go(page, '#/prontos/bots')
  await expect(page.getByRole('main').getByRole('listitem').filter({ hasText: 'Contas do mês' })).toContainText('Você já tem')
  await expect(page.getByRole('button', { name: 'Adicionar Contas do mês' })).toHaveCount(0)
  expect(problems).toEqual([])
})
