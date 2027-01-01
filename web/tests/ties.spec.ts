/** Ties with other systems, in the scene that has some of them tied already. */

import { expect, test, type Page } from '@playwright/test'
import { photographed } from './photos'
import { problemsOf } from './problems'
import { card, dialog } from './regions'

const APP = 'https://mcp.notion.com/mcp'
const linkTo = (config: object) => `cursor://anysphere.cursor-deeplink/mcp/install?name=Notion&config=${Buffer.from(JSON.stringify(config)).toString('base64')}`

async function atSite(page: Page) {
  await page.goto('/?scene=ties#/agentes/dora')
  await page.getByRole('button', { name: 'Mais', exact: true }).click()
  await page.getByRole('button', { name: 'Atender no site' }).click()
  const opened = dialog(page, 'Atender no site')
  await opened.getByRole('switch', { name: /^Ativar/ }).check()
  await opened.getByLabel('Site', { exact: true }).fill('loja.exemplo.com')
  await opened.getByRole('button', { name: 'Salvar' }).click()
  await expect(opened.getByRole('button', { name: 'Copiar o código do site' })).toBeVisible()
  return opened
}

async function visitors(page: Page) {
  await page.goto('/?scene=ties#/agentes/dora?parte=visitantes')
  const list = page.locator('[data-part="visitantes"]')
  await expect(list).toContainText('Vocês entregam no sábado?')
  await list.scrollIntoViewIfNeeded()
  return list
}

async function telling(page: Page) {
  await page.goto('/?scene=ties#/configuracoes/avisos')
  await card(page, 'Canais de aviso').getByRole('button', { name: /^Outro app/ }).click()
  const found = card(page, 'Outro app')
  await expect(found).toContainText('Avisa avisos.loja.example')
  await found.scrollIntoViewIfNeeded()
  return found
}

async function notes(page: Page) {
  await page.goto('/?scene=ties#/configuracoes/dados')
  const found = card(page, 'Notas')
  await found.getByRole('button', { name: 'Usar' }).click()
  await expect(found).toContainText('128 notas')
  await found.scrollIntoViewIfNeeded()
  return found
}

async function localAi(page: Page) {
  await page.goto('/?scene=ties#/configuracoes/modelos')
  const offer = page.getByText('Encontramos o Ollama neste computador')
  await offer.scrollIntoViewIfNeeded()
  return offer
}

async function groups(page: Page) {
  await page.goto('/?scene=ties#/configuracoes/avisos')
  await page.getByRole('button', { name: /^Telegram/ }).click()
  const opened = dialog(page, 'Telegram')
  await expect(opened.getByRole('switch', { name: 'Família' })).toBeChecked()
  return opened
}

async function pasted(page: Page, link: string) {
  await page.goto('/?scene=ties#/configuracoes/conectores')
  await page.getByRole('button', { name: 'Adicionar o seu' }).click()
  const opened = dialog(page, 'Adicionar o seu')
  await opened.getByLabel('Endereço', { exact: true }).fill(link)
  return opened
}

test('a bot answers at a site once it is turned on, and its visitor is answered by a person', async ({ page }) => {
  const problems = problemsOf(page)
  const settings = await atSite(page)
  await settings.getByRole('button', { name: 'Fechar' }).click()
  const list = await visitors(page)
  await list.getByRole('button', { name: 'Responder' }).click()
  const talk = page.getByRole('dialog')
  await talk.getByLabel('Escreva a resposta').fill('Oi, é a Ana')
  await talk.getByRole('button', { name: 'Enviar' }).click()
  await expect(talk).toContainText('Oi, é a Ana')
  await talk.getByRole('button', { name: 'Fechar' }).last().click()
  await expect(list.getByRole('button', { name: 'Responder' })).toHaveCount(0)
  expect(problems).toEqual([])
})

test('the other system is set up, its key is shown once and a call is sent again', async ({ page }) => {
  const problems = problemsOf(page)
  const found = await telling(page)
  await found.getByRole('button', { name: 'Reenviar' }).last().click()
  await expect(found).toContainText('A caminho')
  await found.getByRole('button', { name: 'Configurar' }).click()
  const opened = dialog(page, 'Avisar outro app')
  await opened.getByLabel('Link do outro app').fill('https://outro.example/aviso')
  await opened.getByRole('button', { name: 'Salvar' }).click()
  await expect(opened).toContainText('Aparece só agora')
  await opened.getByRole('button', { name: 'Fechar' }).last().click()
  await expect(found).toContainText('Avisa outro.example')
  expect(problems).toEqual([])
})

test('a pasted link fills only the name and the path, and one with a key is refused', async ({ page }) => {
  const problems = problemsOf(page)
  const opened = await pasted(page, linkTo({ url: APP }))
  const address = opened.getByLabel('Endereço', { exact: true })
  await expect(address).toHaveValue(APP)
  await expect(opened.getByLabel('Nome', { exact: true })).toHaveValue('Notion')
  await expect(opened).toContainText('Confira antes de salvar')
  await address.fill(linkTo({ url: APP, headers: { Authorization: 'Bearer abc' } }))
  await expect(address).toHaveValue('')
  await expect(opened).toContainText('nada dele foi usado')
  expect(problems).toEqual([])
})

test('a connector that did not connect says why', async ({ page }) => {
  await page.goto('/?scene=ties#/configuracoes/conectores')
  await card(page, 'Adicionados por você').getByRole('button', { name: /^Agenda/ }).click()
  await expect(page.getByRole('dialog')).toContainText('Ele exige novo login')
})

test('an app that does not answer as it is added is told why', async ({ page }) => {
  // The address that never answers in the made-up server.
  const opened = await pasted(page, 'http://localhost:9')
  await opened.getByLabel('Nome', { exact: true }).fill('Agenda da loja')
  await opened.getByRole('button', { name: 'Salvar' }).click()
  await expect(opened).toContainText('Não há resposta')
})

test('an AI of this computer is offered until put aside', async ({ page }) => {
  const offer = await localAi(page)
  await page.getByRole('button', { name: 'Agora não' }).click()
  await expect(offer).toHaveCount(0)
})

photographed('the bot at a site', 'f402-loja', async (page) => {
  await atSite(page)
})
photographed('the visitors of a site', 'f402-visitantes', async (page) => {
  await visitors(page)
})
photographed('the groups of Telegram', 'f401-grupos', async (page) => {
  await groups(page)
})
photographed('the other system', 'f403-avisar', async (page) => {
  await telling(page)
})
photographed('the folder of notes', 'f404-notas', async (page) => {
  await notes(page)
})
photographed('a link that fills a connector', 'f405-link', async (page) => {
  await pasted(page, linkTo({ url: APP }))
})
photographed('an AI of this computer', 'f406-ia', async (page) => {
  await localAi(page)
})
