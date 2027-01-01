import { expect, test, type Page } from '@playwright/test'
import { atCareHour } from './drawingDay'
import { photographed } from './photos'
import { problemsOf } from './problems'
import { card } from './regions'

async function open(page: Page, path: string) {
  await atCareHour(page)
  await page.goto(`/?scene=serving#${path}`)
}

const cards = async (page: Page) => {
  await open(page, '/conversa/pix')
  await expect(card(page, 'Atualizar para a 1.4.1')).toBeVisible()
}

async function alone(page: Page) {
  await open(page, '/configuracoes/servidor')
  await card(page, 'Cuidar sozinho').getByRole('switch', { name: 'Cuidar sozinho' }).check()
  await expect(card(page, 'Cuidar sozinho').getByRole('switch', { name: 'Liberar espaço' })).toBeChecked()
}

test('one touch does what the bot prepared, and "not now" leaves it', async ({ page }) => {
  const problems = problemsOf(page)
  await cards(page)
  const update = card(page, 'Atualizar para a 1.4.1')
  await expect(update).toContainText('Em caso de falha, é revertido')
  await update.getByRole('button', { name: 'Atualizar' }).click()
  await expect(update.getByRole('status')).toHaveText('Concluído')
  await expect(update.getByRole('button')).toHaveCount(0)

  const install = card(page, 'Conversor de vídeo')
  await expect(install).toContainText('78 MB, fica no servidor')
  await install.getByRole('button', { name: 'Agora não' }).click()
  await expect(install.getByRole('status')).toHaveText('Adiado')
  await expect(install.getByRole('button')).toHaveCount(0)
  // No address is on the screen.
  await expect(card(page, 'Reiniciar a máquina casa')).not.toContainText('casa.exemplo')
  expect(problems).toEqual([])
})

test('looking after itself comes off, and each thing of it is turned off apart', async ({ page }) => {
  await open(page, '/configuracoes/servidor')
  const care = card(page, 'Cuidar sozinho')
  await expect(care.getByRole('switch')).toHaveCount(1)
  await expect(care.getByRole('switch')).not.toBeChecked()
  await care.getByRole('switch').check()
  for (const name of ['Atualizar o programa', 'Atualizar as IAs', 'Liberar espaço'])
    await expect(care.getByRole('switch', { name })).toBeChecked()
  await expect(care).toContainText('Só avisa quando precisa de você.')
  await care.getByRole('switch', { name: 'Liberar espaço' }).uncheck()
  await expect(care.getByRole('switch', { name: 'Liberar espaço' })).not.toBeChecked()
  await expect(care.getByRole('switch', { name: 'Cuidar sozinho' })).toBeChecked()
})

test('a program installed for a task is removed on the screen', async ({ page }) => {
  await open(page, '/configuracoes/servidor')
  const space = card(page, 'Espaço')
  await space.getByRole('button', { name: 'Remover Conversor de vídeo' }).click()
  await expect(space).not.toContainText('Programas para tarefas')
})

photographed('what the bot prepared for the server', 'serving-cards', cards)
photographed('looking after itself', 'serving-alone', async (page) => {
  await alone(page)
  await card(page, 'Cuidar sozinho').scrollIntoViewIfNeeded()
})
