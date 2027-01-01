import { expect, test, type Page } from '@playwright/test'
import { problemsOf } from './problems'
import { shareBill } from './sharing'

const dialog = (page: Page) => page.getByRole('dialog', { name: 'O que faço com isto?' })
const waiting = (page: Page) => page.evaluate(async () => (await caches.keys()).includes('shared'))

test('what is shared waits for a choice, and then begins a conversation', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still')
  await shareBill(page)
  await expect(page).toHaveURL(/#\/compartilhar/)
  expect(await waiting(page)).toBe(true)
  await dialog(page).getByRole('radio', { name: /Virar tarefa/ }).check()
  await dialog(page).getByRole('textbox', { name: 'Observação (opcional)' }).fill('Vence sexta.')
  await dialog(page).getByRole('button', { name: 'Enviar' }).click()
  await expect(page).toHaveURL(/#\/conversa\//)
  await expect(page.getByText('Transforme isto em uma tarefa, com data se tiver.').first()).toBeVisible()
  expect(await waiting(page)).toBe(false)
  expect(problems).toEqual([])
})

test('it can go to a conversation that is already there', async ({ page }) => {
  await page.goto('/?scene=still')
  await shareBill(page)
  await dialog(page).getByRole('radio', { name: /Adicionar a uma conversa/ }).check()
  await dialog(page).getByRole('combobox', { name: 'Qual conversa' }).selectOption('agenda')
  await dialog(page).getByRole('button', { name: 'Enviar' }).click()
  await expect(page).toHaveURL(/#\/conversa\/agenda/)
  await expect(page.getByText('Veja isto.')).toBeVisible()
})

test('closing forgets what was shared', async ({ page }) => {
  await page.goto('/?scene=still')
  await shareBill(page)
  await dialog(page).getByRole('button', { name: 'Fechar' }).click()
  await expect(dialog(page)).toHaveCount(0)
  expect(await waiting(page)).toBe(false)
})

test('the shortcut to talk opens with the microphone on', async ({ page }) => {
  await page.goto('/?scene=day&voice=on#/falar')
  await expect(page.getByText('Toque na opção correta para colocar no campo, sem enviar.')).toBeVisible()
  await expect(page).toHaveURL(/#\/$/)
})
