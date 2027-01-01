/** In the simple mode no screen asks for an address, a key, a command or where a browser stopped. */

import { expect, test, type Page } from '@playwright/test'
import { atDrawingHour } from './drawingDay'
import { card, dialog, tile } from './regions'

/** The technical fields there were, by what labels them. */
const TYPED = /Endereço|Chave|Comando/

const turnSimple = async (page: Page, more = '') => {
  await atDrawingHour(page)
  await page.goto(`/?scene=still${more}#/configuracoes`)
  await page.getByRole('switch', { name: 'Modo avançado' }).uncheck()
}

/** Goes there without loading the demo again, which would forget the mode. */
const at = (page: Page, hash: string) => page.evaluate((next) => (location.hash = next), hash)

const noneTyped = (page: Page) => expect(page.getByRole('dialog').getByRole('textbox', { name: TYPED })).toHaveCount(0)

test('the store offers no connector of one’s own, and what was set up is still removed by name', async ({ page }) => {
  await turnSimple(page)
  await at(page, '#/prontos/servicos')
  await expect(card(page, 'Adicionados por você')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Adicionar o seu' })).toHaveCount(0)

  await card(page, 'Adicionados por você').getByRole('listitem').first().getByRole('button').first().click()
  const changing = dialog(page, 'Conector')
  await expect(changing.getByRole('textbox', { name: 'Nome' })).toBeVisible()
  await expect(changing.getByRole('button', { name: 'Remover conector' })).toBeVisible()
  await noneTyped(page)
})

test('a service that takes only programs it knows sends nobody to type its address', async ({ page }) => {
  await turnSimple(page)
  await at(page, '#/prontos/servicos')
  await tile(page, 'Figma').click()
  const figma = dialog(page, 'Figma')
  await figma.getByRole('button', { name: 'Ligar', exact: true }).click()
  await expect(figma.getByRole('alert')).toContainText('só aceita programas que já conhece')
  await expect(figma.getByRole('alert')).not.toContainText('Adicionar o seu')
  await expect(figma.getByRole('button', { name: 'Adicionar o seu' })).toHaveCount(0)
})

test('waiting for a service asks for no address the browser stopped at', async ({ page }) => {
  await turnSimple(page)
  await at(page, '#/prontos/servicos')
  await tile(page, 'Notion').click()
  const notion = dialog(page, 'Notion')
  const opened = page.waitForEvent('popup')
  await notion.getByRole('button', { name: 'Ligar', exact: true }).click()
  await (await opened).close()
  await expect(notion.getByRole('button', { name: 'Tentar de novo' })).toBeVisible()
  await expect(notion.getByRole('textbox')).toHaveCount(0)
})

test('a service that only goes back to the computer of the server says so, with a notice to take there', async ({ page }) => {
  await turnSimple(page, '&back=here')
  await at(page, '#/prontos/servicos')
  await tile(page, 'Notion').click()
  const notion = dialog(page, 'Notion')
  await notion.getByRole('button', { name: 'Ligar', exact: true }).click()
  await expect(notion).toContainText('precisa ser conectado no computador do servidor')
  await expect(notion.getByRole('textbox')).toHaveCount(0)
  await notion.getByRole('button', { name: 'Enviar aviso' }).click()
  await expect(notion.getByRole('status')).toHaveText('Aviso enviado.')
})

test('a system of a team is linked with nothing typed', async ({ page }) => {
  await atDrawingHour(page)
  await page.goto('/?scene=teams#/conversa/faculdade')
  await page.getByRole('button', { name: 'Mais opções' }).click()
  await page.getByRole('button', { name: 'Ligar um sistema' }).click()
  const linking = dialog(page, 'Ligar um sistema')
  await expect(linking.getByRole('radio', { name: 'Arquivo' })).toBeVisible()
  await expect(linking.getByRole('radio', { name: 'Endereço' })).toHaveCount(0)
  await noneTyped(page)
})
