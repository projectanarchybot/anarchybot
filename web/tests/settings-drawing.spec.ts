/** What the drawing of the settings shows, and where what it does not show went. */

import { expect, test } from '@playwright/test'
import { openSettings } from './openSettings'
import { backupOptions, card, dialog, programOptions } from './regions'

// Catches the buttons, lines and cards that the server had beyond the drawing coming back.
test('the server shows what is drawn, and the rest is one touch behind its line', async ({ page }) => {
  await openSettings(page, 'servidor', 'scene=still&called=Casa&program=new')
  await expect(page.getByText('Aplica-se a todos os usuários do servidor Casa')).toBeVisible()
  await expect(card(page, 'Este servidor').getByRole('button', { name: 'Renomear' })).toBeVisible()

  const program = card(page, 'O programa')
  await expect(program.getByRole('listitem')).toHaveCount(3)
  await expect(program).toContainText('Versão 1.5 disponível')
  await expect(program).toContainText('Versão atual: 1.4')
  await expect(program.getByRole('switch')).toHaveCount(1)
  const options = await programOptions(page)
  await expect(options.getByRole('switch', { name: 'Iniciar com o computador' })).toBeVisible()
  await expect(options.getByRole('button', { name: 'O que mudou' })).toBeVisible()
  await page.keyboard.press('Escape')

  const backup = card(page, 'Backup')
  await expect(backup.getByRole('button', { name: /Baixar|Restaurar no tempo|Lixeira/ })).toHaveCount(0)
  const restoring = await backupOptions(page)
  for (const name of [/^Restaurar um backup/, 'Restaurar no tempo', 'Baixar um backup', 'Baixar tudo para mudar de lugar', /^Lixeira/])
    await expect(restoring.getByRole('button', { name })).toBeVisible()
  await page.keyboard.press('Escape')

  await page.getByRole('button', { name: /^Mais opções/ }).click()
  const more = dialog(page, 'Mais opções')
  for (const name of [/^Estado do servidor/, /^Acesso de qualquer lugar/]) await expect(more.getByRole('button', { name })).toBeVisible()
})

// Catches the title of the way in, the help and the profile drawn as they were before the drawing.
test('the profile has no card over the name, and the absence is a line with no icon', async ({ page }) => {
  await openSettings(page, 'perfil')
  const absence = card(page, 'Ausência')
  await expect(absence).toContainText('Outra pessoa aprova as solicitações por você')
  await expect(absence.getByRole('button', { name: 'Configurar' })).toBeVisible()
  await expect(absence.locator('svg')).toHaveCount(0)
})

// Catches the levels boxed in grey again, and the other app taking a card of its own.
test('the notices are radios in a plain list, and every channel is a line of one card', async ({ page }) => {
  await openSettings(page, 'aparencia')
  await page.getByRole('switch', { name: 'Modo avançado' }).check()
  await page.evaluate(() => (location.hash = '#/configuracoes/avisos'))
  await expect(card(page, 'Notificar sobre').getByRole('radio', { name: /^Tudo/ })).toBeVisible()
  await expect(card(page, 'Notificar sobre').locator('svg')).toHaveCount(0)
  const places = card(page, 'Canais de aviso')
  for (const name of ['Este navegador', 'Telegram', 'WhatsApp', 'Slack', 'Discord', 'Outro app']) await expect(places.getByRole('listitem').filter({ hasText: name }).first()).toBeVisible()
  await expect(card(page, 'Outro app')).toHaveCount(0)
})

// Catches the card of the preferences coming back beside the drawing, or getting lost.
test('the preferences are with the devices, and not with how it looks', async ({ page }) => {
  await openSettings(page, 'aparencia')
  await expect(card(page, 'Preferências')).toHaveCount(0)
  await openSettings(page, 'dispositivos')
  await expect(card(page, 'Preferências').getByRole('combobox', { name: 'Abrir em' })).toBeVisible()
})

// Catches the blue line that stayed around a card reached by its address.
test('the line around a card reached by its address goes away by itself', async ({ page }) => {
  await openSettings(page, 'avisos')
  const levels = card(page, 'Notificar sobre')
  await expect(levels).toBeFocused()
  await expect(levels).toHaveCSS('outline-style', 'none')
})

// Catches a result of the search wearing a sign of its own, and the small words under a switch.
test('a result is a line of its section, and what a switch says is read at the size of the rest', async ({ page }) => {
  await openSettings(page, 'aparencia')
  await expect(card(page, 'Modo avançado').getByText('Exibe código, terminal e opções técnicas')).toHaveCSS('font-size', '13px')
  await page.evaluate(() => (location.hash = '#/configuracoes'))
  await page.getByRole('searchbox', { name: 'Buscar nas configurações' }).fill('som')
  const results = page.getByRole('main').getByRole('list').first().getByRole('listitem')
  await expect(results.filter({ hasText: 'Não perturbe' })).toContainText('Avisos e sons')
  const signs = await results.filter({ hasText: 'Avisos e sons' }).evaluateAll((all) => all.map((one) => one.querySelector('svg')?.outerHTML.replace(/id="[^"]*"|url\([^)]*\)/g, '')))
  expect(new Set(signs).size).toBe(1)
})

test.describe('on a phone', () => {
  test.use({ viewport: { width: 390, height: 844 } })

  // Catches the phone showing the long page of the computer instead of its own list of rows.
  test('the server is the name, the program and five rows', async ({ page }) => {
    await openSettings(page, 'servidor', 'scene=still&called=Casa')
    const rows = page.getByRole('main').getByRole('list').last().getByRole('listitem')
    await expect(rows).toHaveCount(5)
    await page.getByRole('button', { name: /^Pausar, histórico e remoção/ }).click()
    const rest = dialog(page, 'Pausar, histórico e remoção')
    await expect(rest.getByRole('button', { name: 'Pausar os bots' })).toBeVisible()
    await expect(rest.getByRole('button', { name: 'Remover o servidor' })).toBeVisible()
  })

  test('the notices keep the sound and the exceptions behind their lines', async ({ page }) => {
    await openSettings(page, 'avisos')
    await expect(page.getByRole('button', { name: 'Testar' })).toBeVisible()
    await page.getByRole('button', { name: /^Som de conclusão/ }).click()
    await expect(dialog(page, 'Som de conclusão').getByRole('radio', { name: 'Sino' })).toBeVisible()
  })
})
