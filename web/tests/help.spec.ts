import { readFile } from 'node:fs/promises'
import { expect, test, type Page } from '@playwright/test'
import { openModels } from './conversationMenu'

const settings = async (page: Page) => page.goto('/?scene=still#/configuracoes')

const openHelp = async (page: Page, button = /^Ajuda/) => {
  await settings(page)
  await page.getByRole('button', { name: button }).click()
  return page.getByRole('dialog')
}

test('the first steps are ticked by what was done, and go once closed', async ({ page }) => {
  await page.goto('/?scene=days&voice=on')
  const steps = page.getByRole('region', { name: 'Primeiros passos' })
  await expect(steps).toContainText('2 de 5')
  // Who hears the screen is told which ones are done, not only shown a tick.
  await expect(steps.getByText('Feito', { exact: true })).toHaveCount(2)
  await expect(steps.getByRole('link', { name: /Criar uma rotina/ })).toHaveAttribute('href', '#/rotinas')
  await steps.getByRole('button', { name: 'Não mostrar mais' }).click()
  await expect(steps).toHaveCount(0)
})

test('the month is told on its last day, and its picture is made here', async ({ page }) => {
  await page.clock.setFixedTime(new Date('2026-12-31T12:00:00-03:00'))
  await page.goto('/?scene=days')
  const month = page.getByRole('region', { name: 'Seu dezembro' })
  await expect(month).toContainText('212')
  const saved = page.waitForEvent('download')
  await month.getByRole('button', { name: 'Baixar imagem' }).click()
  expect((await saved).suggestedFilename()).toMatch(/\.png$/)
})

test('the month is not told in the middle of it', async ({ page }) => {
  await page.clock.setFixedTime(new Date('2026-12-15T12:00:00-03:00'))
  await page.goto('/?scene=days')
  await expect(page.getByRole('region', { name: 'Primeiros passos' })).toBeVisible()
  await expect(page.getByRole('region', { name: 'Seu dezembro' })).toHaveCount(0)
})

test('the search of the settings leads to the card and marks it', async ({ page }) => {
  await settings(page)
  await page.getByRole('searchbox', { name: 'Buscar nas configurações' }).fill('gastar')
  // Seen or heard, a result never carries the words it is found by.
  await expect(page.getByText('gasto dinheiro teto')).toHaveCount(0)
  await expect(page.getByRole('button', { name: /^Limite de todos/ })).toHaveAccessibleName(/^Limite de todos\s*Provedores de IA$/)
  await page.getByRole('button', { name: /^Limite de todos/ }).click()
  await expect(page.getByRole('region', { name: 'Limite de todos' })).toBeFocused()
  await page.getByRole('searchbox', { name: 'Buscar nas configurações' }).fill('xyzw')
  await expect(page.getByRole('status').filter({ hasText: 'Nada com essas palavras' })).toBeVisible()
})

test('an answer is found as it is typed, and its button goes there', async ({ page }) => {
  const help = await openHelp(page)
  await help.getByRole('searchbox').fill('repetir')
  await help.getByText('Como faço algo se repetir?').click()
  await help.getByRole('button', { name: 'Ver as rotinas' }).click()
  await expect(page).toHaveURL(/#\/rotinas$/)
  await expect(page.getByRole('dialog')).toHaveCount(0)
})

test('a problem is told in a file that is read before it is saved', async ({ page }) => {
  const help = await openHelp(page)
  await help.getByRole('button', { name: /^Relatar um problema/ }).click()
  await help.getByRole('textbox', { name: 'O que aconteceu?' }).fill('A foto não abre')
  await help.getByRole('button', { name: 'Ver o que será enviado' }).click()
  await expect(help).toContainText('A foto não abre')
  await expect(help).toContainText('Versão:')
  await help.getByRole('button', { name: 'Voltar' }).click()
  await help.getByRole('switch', { name: /Incluir dados do programa/ }).uncheck()
  const saved = page.waitForEvent('download')
  await help.getByRole('button', { name: 'Baixar' }).click()
  const file = await saved
  expect(file.suggestedFilename()).toBe('anarchy-problema.txt')
  expect(await readFile(await file.path(), 'utf8')).toBe('anarchy: um problema\n\nO que aconteceu:\nA foto não abre\n')
})

test('a model that is not used leaves the list, and can come back', async ({ page }) => {
  await page.goto('/?scene=inside#/conversa/dentista')
  const models = await openModels(page)
  // Among the models: the dialog also has the radios of the program, which come first.
  const other = models.getByRole('radiogroup', { name: 'Modelo de Nina' }).getByRole('radio', { checked: false }).first()
  const name = (await other.locator('..').locator('span > span').first().textContent())?.trim() ?? ''
  await models.getByRole('button', { name: 'Esconder os que não uso' }).click()
  await models.getByRole('switch', { name }).uncheck()
  await models.getByRole('button', { name: 'Pronto' }).click()
  await expect(models.getByRole('radio', { name })).toHaveCount(0)
  await models.getByRole('button', { name: 'Esconder os que não uso' }).click()
  await models.getByRole('switch', { name }).check()
  await models.getByRole('button', { name: 'Pronto' }).click()
  await expect(models.getByRole('radio', { name })).toHaveCount(1)
})

// Catches a piece that opens later and was not given its Spanish file.
test('who reads in Spanish is told everything in it', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('language', 'es'))
  await page.goto('/?scene=days')
  await expect(page.getByRole('region', { name: 'Primeros pasos' })).toBeVisible()
  await expect(page.locator('html')).toHaveAttribute('lang', 'es-419')
  const help = await openHelp(page, /^Ayuda/)
  await help.getByRole('searchbox').fill('repita')
  await expect(help.getByText('¿Cómo hago que algo se repita?')).toBeVisible()
})
