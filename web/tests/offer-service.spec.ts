/** A bot that offers a service: the card under its answer, refused, abandoned, and linked. */

import { expect, test, type Page } from '@playwright/test'
import { atDrawingHour } from './drawingDay'
import { photographed } from './photos'
import { problemsOf } from './problems'
import { card, dialog } from './regions'

const open = async (page: Page) => {
  await atDrawingHour(page)
  await page.goto('/?scene=offering#/conversa/lista')
  await expect(card(page, 'Conectar Todoist')).toBeVisible()
}

const offer = (page: Page) => card(page, 'Conectar Todoist')
const link = (page: Page) => offer(page).getByRole('button', { name: 'Conectar Todoist' })

photographed('the card of a service is under the answer', 'offer-service', async (page) => {
  await open(page)
  await expect(offer(page)).toContainText('Após conectar, a conversa continua de onde parou.')
})

test('not now takes the card away, from the keyboard', async ({ page }) => {
  await open(page)
  await offer(page).getByRole('button', { name: 'Agora não' }).press('Enter')
  await expect(offer(page)).toHaveCount(0)
})

test('given up halfway the card stays, and once linked the conversation goes on by itself', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  await link(page).press('Enter')
  const todoist = dialog(page, 'Todoist')
  await expect(todoist).toContainText('Oficial, do próprio Todoist')
  await page.keyboard.press('Escape')
  await expect(todoist).toHaveCount(0)
  await expect(link(page)).toBeVisible()

  await link(page).click()
  const opened = page.waitForEvent('popup')
  await todoist.getByRole('button', { name: 'Conectar', exact: true }).click()
  await (await opened).close()
  await todoist.getByRole('textbox', { name: /Cole o endereço/ }).fill('http://127.0.0.1:4317/oauth/return?code=1&state=2')
  await todoist.getByRole('button', { name: 'Concluir' }).click()

  await expect(page.getByText('Pronto: mandei as 6 tarefas para o seu Todoist.')).toBeVisible()
  await expect(offer(page)).toHaveCount(0)
  await expect(todoist).toHaveCount(0)
  expect(problems).toEqual([])
})
