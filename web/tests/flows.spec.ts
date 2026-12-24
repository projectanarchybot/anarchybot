import { expect, test, type Page } from '@playwright/test'

const name = (page: Page) => page.getByRole('textbox', { name: 'Nome do fluxo' })
const path = (page: Page) => page.getByRole('region', { name: 'Caminho' })
const task = (page: Page, step: number) => page.getByRole('textbox', { name: `O que fazer no passo ${step}` })
const node = (page: Page, title: string) => path(page).getByRole('button', { name: new RegExp(title) })

test('a flow going on is drawn step by step, with its ifs', async ({ page }) => {
  await page.goto('/?scene=paths#/fluxos')
  await expect(page.getByRole('navigation', { name: 'Fluxos' }).getByRole('link')).toContainText([/Viagem para Recife\s*Passo 2 de 4/, /Espera você/, /Dia 31/])
  await expect(node(page, 'Comparar hotéis')).toContainText('Pronto')
  await expect(node(page, 'Conferir o preço')).toContainText('Fazendo')
  await expect(node(page, 'Escolher o hotel')).toContainText('Se couber no valor')
  await expect(node(page, 'Pôr na agenda')).toContainText('Na fila')
})

test('a way more is made after a step, and taken out again', async ({ page }) => {
  await page.goto('/?scene=still#/fluxos/publicar')
  await node(page, 'Implementar o pedido').click()
  await page.getByRole('button', { name: 'Mais um caminho' }).click()
  await page.getByRole('textbox', { name: 'Quando ir pelo caminho 1' }).fill('Se der certo')
  await page.getByRole('textbox', { name: 'Quando ir pelo caminho 2' }).fill('Se não der')
  await node(page, 'Passo 3').click()
  await task(page, 3).fill('Conte o que houve')
  await page.getByRole('button', { name: 'Salvar' }).click()
  await expect(node(page, 'Conte o que houve')).toContainText('Se não der')

  await node(page, 'Implementar o pedido').click()
  await page.getByRole('button', { name: 'Tirar o caminho 2' }).click()
  await expect(node(page, 'Conte o que houve')).toHaveCount(0)
})

test('a bot is put on the path, moved and taken out', async ({ page }) => {
  await page.goto('/?scene=still#/fluxos/publicar')
  await node(page, 'Publicar a versão').click()
  await page.getByRole('button', { name: 'Pôr Tobias no caminho' }).click()
  await task(page, 4).fill('Avise o time')
  await page.getByRole('button', { name: 'Mover o passo 4' }).click()
  await page.getByRole('button', { name: 'Subir' }).click()
  await expect(task(page, 3)).toHaveValue('Avise o time')
  await page.getByRole('button', { name: 'Tirar passo' }).click()
  await expect(node(page, 'Avise o time')).toHaveCount(0)
})

test('an example begins a new flow', async ({ page }) => {
  await page.goto('/?scene=still#/fluxos')
  await page.getByRole('button', { name: 'Exemplos' }).click()
  await page.getByRole('button', { name: 'Usar Viagem' }).click()
  await expect(name(page)).toHaveValue('Viagem')
  await expect(node(page, 'Achar mais barato')).toContainText('Se passar do valor')

  // An example chooses no bot: each step of one asks, and nothing is saved before.
  const save = page.getByRole('button', { name: 'Salvar' })
  const steps = [[1, 'Comparar hotéis'], [2, 'Conferir o preço'], [4, 'Achar mais barato'], [5, 'Pôr na agenda']] as const
  for (const [number, title] of steps) {
    await expect(save).toBeDisabled()
    await node(page, title).click()
    const who = page.getByRole('combobox', { name: `Bot do passo ${number}` })
    await expect(who).toHaveValue('')
    await who.selectOption({ index: 1 })
  }
  await save.click()
  await expect(page.getByRole('button', { name: 'Fazer agora' })).toBeEnabled()
})

test('what a bot proposed is read, then accepted or refused', async ({ page }) => {
  await page.goto('/?scene=still#/fluxos/semana')
  await expect(page.getByText('Um bot propôs este fluxo')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Fazer agora' })).toHaveCount(0)
  await node(page, 'Ler o que chegou').click()
  await expect(task(page, 1)).toBeDisabled()
  await page.getByRole('button', { name: 'Aceitar' }).click()
  await expect(page.getByRole('button', { name: 'Fazer agora' })).toBeVisible()
  await expect(task(page, 1)).toBeEnabled()

  // What the demonstration was told is forgotten, so that it is proposed again.
  await page.reload()
  await page.getByRole('button', { name: 'Recusar' }).click()
  await expect(page.getByRole('navigation', { name: 'Fluxos' }).getByRole('link', { name: /Semana em ordem/ })).toHaveCount(0)
})

test('the person chooses the way at a step of theirs', async ({ page }) => {
  await page.goto('/?scene=paths#/conversa/aniversario')
  const ways = page.getByRole('group', { name: 'Escolha o caminho' })
  await expect(ways.getByRole('button')).toHaveText(['Em casa', 'No parque'])
  await ways.getByRole('button', { name: 'No parque' }).click()
  await expect(ways).toHaveCount(0)
})

test('on a phone a flow is a list from top to bottom', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=paths#/fluxos')
  await page.getByRole('main').getByRole('link', { name: /Viagem para Recife/ }).click()
  const steps = page.getByRole('list', { name: 'Caminho' })
  await steps.getByRole('button', { name: /Pôr na agenda/ }).click()
  await expect(task(page, 5)).toHaveValue('Marque os dias da viagem e avise a família no grupo.')
})
