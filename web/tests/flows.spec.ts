import { expect, test, type Page } from '@playwright/test'
import { photographed } from './photos'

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
  await expect(node(page, 'Adicionar à agenda')).toContainText('Na fila')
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
  await page.getByRole('button', { name: 'Remover o caminho 2' }).click()
  await expect(node(page, 'Conte o que houve')).toHaveCount(0)
})

test('a bot is put on the path, moved and taken out', async ({ page }) => {
  await page.goto('/?scene=still#/fluxos/publicar')
  await node(page, 'Publicar a versão').click()
  await page.getByRole('button', { name: 'Adicionar Tobias ao caminho' }).click()
  await task(page, 4).fill('Avise o time')
  await page.getByRole('button', { name: 'Mover o passo 4' }).click()
  await page.getByRole('button', { name: 'Subir' }).click()
  await expect(task(page, 3)).toHaveValue('Avise o time')
  await page.getByRole('button', { name: 'Remover passo' }).click()
  await expect(node(page, 'Avise o time')).toHaveCount(0)
})

test('an example begins a new flow', async ({ page }) => {
  await page.goto('/?scene=still#/fluxos')
  await page.getByRole('button', { name: 'Exemplos' }).click()
  await page.getByRole('button', { name: 'Usar Viagem' }).click()
  await expect(name(page)).toHaveValue('Viagem')
  await expect(node(page, 'Encontrar mais barato')).toContainText('Se passar do valor')

  // An example chooses no bot: each step of one asks, and nothing is saved before.
  const save = page.getByRole('button', { name: 'Salvar' })
  const steps = [[1, 'Comparar hotéis'], [2, 'Conferir o preço'], [4, 'Encontrar mais barato'], [5, 'Adicionar à agenda']] as const
  for (const [number, title] of steps) {
    await expect(save).toBeDisabled()
    await node(page, title).click()
    const who = page.getByRole('combobox', { name: `Bot do passo ${number}` })
    await expect(who).toHaveValue('')
    await who.selectOption({ index: 1 })
  }
  await save.click()
  await expect(page.getByRole('button', { name: 'Executar agora' })).toBeEnabled()
})

test('what a bot proposed is read, then accepted or refused', async ({ page }) => {
  await page.goto('/?scene=still#/fluxos/semana')
  await expect(page.getByText('Um bot propôs este fluxo')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Executar agora' })).toHaveCount(0)
  await node(page, 'Ler o que chegou').click()
  await expect(task(page, 1)).toBeDisabled()
  await page.getByRole('button', { name: 'Aceitar' }).click()
  await expect(page.getByRole('button', { name: 'Executar agora' })).toBeVisible()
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

test('a flow is set to begin at an hour from the start of its path', async ({ page }) => {
  await page.goto('/?scene=still#/fluxos/publicar')
  await page.getByRole('button', { name: 'Como começa: Eu começo' }).click()
  await page.getByRole('button', { name: /^Num horário/ }).click()
  await expect(page.getByRole('textbox', { name: 'Nome da rotina' })).toHaveValue('Publicar mudança')
})

test('on a phone a flow is a list from top to bottom', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=paths#/fluxos')
  await page.getByRole('main').getByRole('link', { name: /Viagem para Recife/ }).click()
  const steps = page.getByRole('list', { name: 'Caminho' })
  await steps.getByRole('button', { name: /Pôr na agenda/ }).click()
  await expect(task(page, 5)).toHaveValue('Marque os dias da viagem e avise a família no grupo.')
})

test('steps at once are drawn in a box, with the way back and what each waits for', async ({ page }) => {
  await page.goto('/?scene=together#/fluxos/festa')
  await expect(path(page).getByText('Ao mesmo tempo', { exact: true })).toBeVisible()
  await expect(path(page).getByText('Volta até 3 vezes')).toBeVisible()
  await expect(node(page, 'Juntar tudo')).toContainText('Espera os três')
  await expect(node(page, 'Preço do salão')).toContainText('Fazendo')
  await node(page, 'Conferir a conta').click()
  await expect(page.getByRole('combobox', { name: 'Se o resultado não for aceito, volta para' })).toHaveValue('4')
  await page.getByRole('button', { name: 'Uma vez a mais' }).click()
  await expect(page.getByRole('group', { name: 'No máximo' })).toContainText('4 vezes')
  await expect(page.getByRole('combobox', { name: 'Prazo' })).toHaveValue('120')
  await expect(page.getByRole('radio', { name: 'Avisar-me' })).toBeChecked()
})

test('the keyboard alone puts a step beside another', async ({ page }) => {
  await page.goto('/?scene=still#/fluxos/publicar')
  await node(page, 'Revisar o que mudou').focus()
  await page.keyboard.press('Enter')
  await page.getByRole('button', { name: 'Mais um ao mesmo tempo' }).focus()
  await page.keyboard.press('Enter')
  await task(page, 3).fill('Confira os textos')
  await expect(path(page).getByText('Ao mesmo tempo', { exact: true })).toBeVisible()
  await page.getByRole('button', { name: 'Salvar' }).click()
  await expect(node(page, 'Publicar a versão')).toContainText('Espera os dois')
})

test('a version of before is brought back as a new one', async ({ page }) => {
  await page.goto('/?scene=together#/fluxos/festa')
  await page.getByRole('button', { name: 'Versões' }).click()
  const dialog = page.getByRole('dialog', { name: 'Versões de Festa do Théo' })
  await expect(dialog.getByRole('listitem')).toContainText([/Rui, Dora e Ivo juntos/, /Entrou: Conferir a conta/, /Entrou: Lista de convidados/, /Primeira/])
  await dialog.getByRole('button', { name: 'Voltar para a versão 2' }).click()
  await expect(dialog).toHaveCount(0)
  await expect(node(page, 'Conferir a conta')).toHaveCount(0)
})

test('a flow is done for each item of a list', async ({ page }) => {
  await page.goto('/?scene=together#/fluxos/mes')
  await page.getByRole('button', { name: 'Executar agora' }).click()
  await page.getByRole('button', { name: 'Para cada item' }).click()
  const dialog = page.getByRole('dialog', { name: 'Fazer para cada item' })
  await expect(dialog).toContainText('Tabela de Dora, 24 linhas')
  await expect(dialog).toContainText(/Deve gastar uns US\$\s0,80 no total/)
  await dialog.getByRole('button', { name: 'Começar' }).click()
  const card = page.getByRole('region', { name: 'Clientes de dezembro' })
  await expect(card).toContainText('1 de 24')
  await expect(card).toContainText(/O primeiro está pronto.*Deve gastar uns US\$\s0,80 no total/)
  await card.getByRole('button', { name: 'Fazer os outros' }).click()
  await expect(card.getByRole('button', { name: 'Fazer os outros' })).toHaveCount(0)
  await page.getByRole('button', { name: 'Parar', exact: true }).click()
  await expect(page.getByRole('region', { name: 'Clientes de dezembro' })).toContainText('Parado')
})

test('a list under way says how far it is and what was passed over', async ({ page }) => {
  await page.goto('/?scene=trouble#/fluxos/clientes')
  const card = page.getByRole('region', { name: 'Clientes de dezembro' })
  await expect(card).toContainText('14 de 24, faltam uns 9 min')
  await expect(card.getByRole('listitem')).toContainText([/Padaria do Zé.*Fazendo/, /Ótica Luz.*Sem telefone na linha.*Pulou/])
})

test('a step that failed is tried again, and a late one gets more time', async ({ page }) => {
  await page.goto('/?scene=trouble#/fluxos/salao')
  const failed = page.getByRole('region', { name: 'Preço do salão' })
  await expect(failed).toContainText('Preço do salão não terminou')
  await expect(failed).toContainText('Rui já tentou novamente.')
  await failed.getByRole('button', { name: 'Tentar novamente' }).click()
  await expect(failed).toHaveCount(0)

  await page.goto('/?scene=trouble#/fluxos/comida')
  const late = page.getByRole('region', { name: 'Comida e bolo' })
  await expect(late).toContainText('Comida e bolo passou das 2 horas')
  await late.getByRole('button', { name: 'Dar mais 1 hora' }).click()
  await expect(late).toHaveCount(0)
})

async function paused(page: Page) {
  await page.goto('/?scene=still#/fluxos/publicar')
  await page.getByRole('button', { name: 'Pausar', exact: true }).click()
  await expect(page.getByText('Nada o inicia sozinho. Manualmente, ele ainda é executado.')).toBeVisible()
}

test('a flow is paused and goes on', async ({ page }) => {
  await paused(page)
  await page.getByRole('button', { name: 'Continuar', exact: true }).click()
  await expect(page.getByRole('button', { name: 'Pausar', exact: true })).toBeVisible()
})

photographed('a flow that waits', 'flow-paused', paused)
