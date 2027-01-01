/** Entering an account by our one registration: a touch, with nothing to register or copy. */

import { expect, test, type Page } from '@playwright/test'
import { atDrawingHour } from './drawingDay'
import { faultless, problemsOf } from './problems'
import { dialog } from './regions'

const open = async (page: Page, path: string) => {
  await atDrawingHour(page)
  await page.goto(path)
}
const enter = (page: Page, name: string) => page.getByRole('button', { name: `Entrar com ${name}` })

test('e-mail is entered with Google, and the screen waits for the way back', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '/?scene=day&entry#/email')
  await expect(enter(page, 'Microsoft')).toBeVisible()
  for (const name of ['Google', 'Microsoft']) await expect.poll(() => enter(page, name).locator('img').evaluate((mark: HTMLImageElement) => mark.naturalWidth)).toBeGreaterThan(0)
  await faultless(page, problems)
  const opened = page.waitForEvent('popup')
  await enter(page, 'Google').click()
  await opened
  await expect(page.getByText('Conclua o acesso ao Google na outra aba.')).toBeVisible()
  // The screen is named in the address, so that what arrives first does not take it off.
  await expect(page).toHaveURL(/#\/email\/ligar$/)
  await faultless(page, problems)
})

test('the calendar is entered with Google only, and says when that is out', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '/?scene=day&entry=down#/agenda')
  await expect(enter(page, 'Google')).toBeVisible()
  await expect(enter(page, 'Microsoft')).toHaveCount(0)
  await expect(page.getByText('Entrar com a conta está indisponível no momento. Volta automaticamente.')).toBeVisible()
  await faultless(page, problems)
})

test('a server with no registration at all shows only what is typed', async ({ page }) => {
  await open(page, '/?scene=day#/email')
  await expect(page.getByRole('heading', { name: 'Conectar o e-mail' })).toBeVisible()
  await expect(page.getByRole('button', { name: /^Entrar com/ })).toHaveCount(0)
})

test('the store asks for no registration of what is entered by ours', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '/?scene=store&entry#/prontos/servicos')
  await page.getByRole('main').getByRole('button').filter({ has: page.getByText('Google', { exact: true }) }).first().click()
  const google = dialog(page, 'Google')
  await expect(google.getByRole('heading', { name: 'O que conectar' })).toBeVisible()
  await expect(google).not.toContainText('Falta o cadastro')
  await expect(google).not.toContainText('Disponível em breve')
  await expect(google.getByLabel('ID do cliente')).toHaveCount(0)
  await expect(google.getByRole('button', { name: 'Salvar' })).toHaveCount(0)
  await google.getByRole('button', { name: /^Gmail/ }).click()
  const gmail = dialog(page, 'Gmail')
  await gmail.getByRole('button', { name: 'Conectar', exact: true }).click()
  await expect(gmail).toContainText('Conclua o acesso ao Gmail na outra aba.')
  expect(problems).toEqual([])
})
