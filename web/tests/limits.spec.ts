import { expect, test, type Page } from '@playwright/test'
import { folded } from './arranged'
import { keepThirty, limitForDay, openLimit, saveForDay, tightCard } from './tight'

/** The hour of the drawings, a Tuesday. */
const NOW = '2026-12-22T14:33:00-03:00'

async function open(page: Page, address: string) {
  await page.clock.setFixedTime(NOW)
  await page.goto(address)
}

const limitsWindow = (page: Page) => page.getByRole('dialog', { name: 'Limites das contas' })
const account = (page: Page, name: string) => page.getByRole('region', { name })
/** A line of the accounts that wait their turn. */
const inLine = (page: Page, name: string) => limitsWindow(page).getByRole('button', { name: new RegExp(`\\d\\s*${name}`) })

test('the window opens from the month, tells each account and lets another one be used', async ({ page }) => {
  await open(page, '/?scene=still#/uso')
  await page.getByRole('button', { name: 'Limites das contas' }).click()
  const main = account(page, 'Claude, Pessoal')
  await expect(main).toContainText('Plano Max')
  await expect(main).toContainText('80% restante')
  await expect(main).toContainText('Renova hoje, 17:10')
  await expect(main).toContainText('Termina antes, amanhã')
  await expect(inLine(page, 'Claude, Trabalho')).toContainText('Seg., 9:00')
  await expect(account(page, 'Codex, Pessoal')).toContainText('Volta às 16:40')
  await expect(account(page, 'Codex, Pessoal')).toContainText('Chegou no limite')
  await expect(account(page, 'Gemini')).toContainText(/US\$\s4,10\s*em dezembro/)
  await expect(limitsWindow(page)).toContainText('Verificado agora')

  await inLine(page, 'Claude, Trabalho').click()
  const details = page.getByRole('dialog', { name: 'Trabalho' })
  await expect(details).toContainText('Renova quando você usar')
  await details.getByRole('button', { name: 'Usar esta: Claude, Trabalho' }).click()
  await expect(details).toHaveCount(0)
  await expect(account(page, 'Claude, Trabalho')).toContainText('100% restante')
  await expect(inLine(page, 'Claude, Pessoal')).toBeVisible()

  await limitsWindow(page).getByRole('button', { name: 'Fechar' }).click()
  await expect(limitsWindow(page)).toHaveCount(0)
  await expect(page.getByRole('heading', { level: 1, name: 'Consumo' })).toBeVisible()
})

test('an account is added from the window, which stays open', async ({ page }) => {
  await open(page, '/?scene=still#/uso')
  await page.getByRole('button', { name: 'Limites das contas' }).click()
  await limitsWindow(page).getByRole('button', { name: 'Adicionar conta' }).click()
  const adding = page.getByRole('dialog', { name: 'Adicionar conta' })
  await adding.getByRole('button', { name: 'Fechar' }).click()
  await expect(adding).toHaveCount(0)
  await expect(limitsWindow(page)).toBeVisible()
})

test('the rings at the foot of the bar tell what is least left, and open the window', async ({ page }) => {
  await open(page, '/?scene=still#/')
  await expect(page.getByRole('button', { name: /Pessoal\W*No limite.*Limite do Codex/ })).toBeVisible()
  await page.getByRole('button', { name: /Pessoal\W*25%.*Depois, Trabalho.*Limite do Claude/ }).click()
  await expect(limitsWindow(page)).toBeVisible()
})

test('the way to every app stays whole in a low window, with the bar full and the rings under it', async ({ page }) => {
  await folded(page)
  await page.setViewportSize({ width: 1024, height: 768 })
  await open(page, '/?scene=still#/')
  await expect(page.getByRole('button', { name: 'Codex: chegou no limite' })).toBeInViewport({ ratio: 1 })
  await expect(page.getByRole('navigation', { name: 'Seções' }).getByRole('link', { name: 'Apps' })).toBeInViewport({ ratio: 1 })
})

test('on the phone the limits are a screen of their own, with the way back to the month', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await open(page, '/?scene=still#/uso')
  await page.getByRole('button', { name: 'Limites das contas' }).click()
  await expect(page.getByRole('heading', { level: 2, name: 'Limites das contas' })).toBeVisible()
  await expect(account(page, 'Claude, Pessoal')).toContainText('25% restante')
  await expect(page.getByRole('button', { name: /restante do limite|chegou no limite|Limite do (Claude|Codex)/ })).toHaveCount(0)
  await page.getByRole('link', { name: 'Voltar' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Consumo' })).toBeVisible()
})

test('the month tells what kind of asking it went to', async ({ page }) => {
  await open(page, '/?scene=still#/uso')
  const rows = page.getByRole('main')
  await expect(rows).toContainText(/Suas conversas\s*O que você pediu\s*US\$\s11,30/)
  await expect(rows).toContainText(/Rotinas e automações\s*O que foi executado automaticamente\s*US\$\s4,90/)
  await expect(rows).toContainText(/Um bot pediu a outro\s*Ajuda entre eles\s*US\$\s2,20/)
})

test('the part kept, the spare and the limit of the day are changed in the settings', async ({ page }) => {
  await open(page, '/?scene=still#/configuracoes/provedores')
  const card = tightCard(page)
  await expect(card).toContainText('20% de cada limite é reservado para as suas conversas')
  await keepThirty(page)

  await expect(card).toContainText('Codex, GPT-5.6. Responde se a principal cair')
  await card.getByRole('button', { name: 'Mudar a reserva' }).click()
  await page.getByRole('dialog', { name: 'Reserva' }).getByRole('button', { name: 'Sem reserva' }).click()
  await expect(card).toContainText('Nenhuma conta responde se a principal cair')

  await openLimit(page)
  await expect(limitForDay(page)).toHaveValue('3')
  await saveForDay(page, '5')
  await openLimit(page)
  await expect(limitForDay(page)).toHaveValue('5')
  await expect(page.getByRole('spinbutton', { name: 'Limite do mês, em US$' })).toHaveValue('50')
})
