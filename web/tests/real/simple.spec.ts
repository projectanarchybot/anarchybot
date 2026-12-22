import { expect, type Page } from '@playwright/test'
import { problemsOf } from '../problems'
import { test, type RealServer } from './server'

const heading = (page: Page, name: string | RegExp) => page.getByRole('heading', { level: 1, name })
const day = (page: Page) => page.getByRole('region', { name: 'Seu dia' })
const askBox = (page: Page) => page.getByRole('textbox', { name: 'Peça, anote ou pergunte' })
const today = (page: Page) => heading(page, /^(Bom dia|Boa tarde|Boa noite), Marina$/)

/** The first use, as far as the day of the person. */
async function meet(page: Page, server: RealServer): Promise<void> {
  await page.goto(server.link)
  await expect(heading(page, 'Quem vai te ajudar?')).toBeVisible()
  await page.getByRole('textbox', { name: 'Nome do assistente' }).fill('Lia')
  await page.getByRole('textbox', { name: 'Como chama você' }).fill('Marina')
  await page.getByRole('button', { name: 'Continuar' }).click()
  await expect(heading(page, 'No que Lia ajuda primeiro?')).toBeVisible()
  await page.getByRole('button', { name: 'Agenda e lembretes' }).click()
  // The computer has an account already, so there is no third step.
  await page.getByRole('button', { name: 'Começar' }).click()
  await expect(today(page)).toBeVisible()
}

async function ask(page: Page, request: string): Promise<void> {
  await askBox(page).fill(request)
  await askBox(page).press('Enter')
}

const goHome = (page: Page) => page.getByRole('link', { name: 'Hoje' }).click()

test('the first use ends on the day, and the first request is answered', async ({ page, server }) => {
  const problems = problemsOf(page)
  await meet(page, server)
  await expect(page.getByRole('link', { name: 'Falar com Lia' })).toBeVisible()

  await ask(page, 'echo Anotado.')
  await expect(page.locator('article').last()).toContainText('Anotado.')
  // What the assistant said first is kept like any conversation.
  await goHome(page)
  await page.reload()
  await expect(today(page)).toBeVisible()
  expect(problems).toEqual([])
})

test('the day shows what waits for a yes, what is being done and what was done', async ({ page, server }) => {
  await meet(page, server)
  await ask(page, 'use bash make')
  await expect(page.getByRole('region', { name: 'Lia quer rodar um comando' })).toBeVisible()
  await goHome(page)
  await expect(page.getByRole('region', { name: 'Espera seu sim' })).toContainText('make')

  await ask(page, 'slow')
  await expect(page.locator('article').last()).toContainText('...')
  await goHome(page)
  await expect(day(page)).toContainText('Lia')
  await expect(day(page)).not.toContainText('Nada marcado')
})

test('the advanced mode is turned on and off, and stays after a reload', async ({ page, server }) => {
  await meet(page, server)
  const agents = page.getByRole('link', { name: 'Agentes' })
  await expect(agents).toHaveCount(0)

  await page.getByRole('link', { name: 'Configurações' }).click()
  await page.getByRole('switch', { name: 'Modo avançado' }).check()
  await expect(agents).toBeVisible()
  await page.reload()
  await expect(agents).toBeVisible()

  await page.getByRole('switch', { name: 'Modo avançado' }).uncheck()
  await expect(agents).toHaveCount(0)
  await expect(page.getByRole('link', { name: 'Falar com Lia' })).toBeVisible()
})
