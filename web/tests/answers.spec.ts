import { expect, test, type Page } from '@playwright/test'
import { faultless, problemsOf } from './problems'

const WIDTHS = { computer: { width: 1440, height: 900 }, phone: { width: 390, height: 844 } }
const open = (page: Page, conversation: string) => page.goto(`/?scene=ideas#/conversa/${conversation}`)
const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()

/** The pictures of a page before and after, which the demonstration has no files for. */
async function pictures(page: Page): Promise<void> {
  const svg = (color: string) => `<svg xmlns="http://www.w3.org/2000/svg" width="320" height="220"><rect width="320" height="220" fill="${color}"/></svg>`
  await page.route('**/files/antes', (route) => route.fulfill({ contentType: 'image/svg+xml', body: svg('#d3d8e2') }))
  await page.route('**/files/depois', (route) => route.fulfill({ contentType: 'image/svg+xml', body: svg('#ec9a55') }))
}

const STATES: { shot: string; conversation: string; ready: (page: Page) => Promise<void> }[] = [
  { shot: 'prova', conversation: 'luz', ready: (page) => expect(page.getByRole('region', { name: 'O que foi conferido' })).toContainText('Comprovante') },
  { shot: 'antes-depois', conversation: 'capa', ready: (page) => expect(page.getByRole('img', { name: 'Depois' })).toBeVisible() },
  { shot: 'nao-conferi', conversation: 'troca', ready: (page) => expect(page.getByRole('button', { name: 'Olhar de novo amanhã' })).toBeVisible() },
  { shot: 'linhas', conversation: 'pedido', ready: (page) => expect(page.getByText('1 de 3 prontas. Uma não espera a outra.')).toBeVisible() },
  {
    shot: 'linha-tocada',
    conversation: 'pedido',
    ready: async (page) => {
      await page.getByRole('button', { name: /Ração/ }).click()
      await expect(page.getByRole('button', { name: 'Parar só esta' })).toBeVisible()
      await expect(page.getByRole('button', { name: 'Dar a outro bot' })).toBeVisible()
    },
  },
  {
    shot: 'perguntar-uma-vez',
    conversation: 'grupo',
    ready: async (page) => {
      await page.getByRole('textbox', { name: /Pergunte/ }).fill('@Dora tem ração?')
      await expect(page.getByRole('button', { name: 'Perguntar uma vez' })).toBeVisible()
      await expect(page.getByText('Não está neste grupo')).toBeVisible()
    },
  },
  { shot: 'respondeu-uma-vez', conversation: 'grupo', ready: (page) => expect(page.getByText('Respondeu uma vez. Não está no grupo.')).toBeVisible() },
]

for (const theme of ['light', 'dark'] as const) {
  for (const [width, size] of Object.entries(WIDTHS)) {
    for (const { shot, conversation, ready } of STATES) {
      test(`${shot} on ${width}, ${theme}`, async ({ page }) => {
        const problems = problemsOf(page)
        await page.emulateMedia({ colorScheme: theme, reducedMotion: 'reduce' })
        await page.setViewportSize(size)
        await pictures(page)
        await open(page, conversation)
        await ready(page)
        await page.screenshot({ path: `shots/entrega-${shot}-${width}-${theme}.png` })
        await faultless(page, problems)
      })
    }

    test(`a bot brought into a call on ${width}, ${theme}`, async ({ page }) => {
      const problems = problemsOf(page)
      await page.emulateMedia({ colorScheme: theme, reducedMotion: 'reduce' })
      await page.setViewportSize(size)
      await page.goto('/?scene=still&voice=on&call=listening#/conversa/presente')
      await press(page, 'Ligar')
      await page.screenshot({ path: `shots/entrega-barra-${width}-${theme}.png` })
      await press(page, 'Chamar')
      const window = page.getByRole('dialog', { name: 'Chamar para a ligação' })
      await expect(window).toContainText('Quem entra ouve só daqui em diante.')
      await page.screenshot({ path: `shots/entrega-chamar-${width}-${theme}.png` })
      const first = window.getByRole('button', { name: /^Chamar / }).first()
      const name = (await first.getAttribute('aria-label'))!.replace('Chamar ', '')
      await first.click()
      await expect(page.getByText(`${name} entrou`)).toBeVisible()
      await expect(page.getByText('Ouve desde 2:14')).toBeVisible()
      await page.screenshot({ path: `shots/entrega-dois-${width}-${theme}.png` })
      await faultless(page, problems)
      await press(page, `Tirar ${name}`)
      await expect(page.getByText(`${name} entrou`)).toHaveCount(0)
    })
  }
}

test('the five buttons of a call fit the narrowest phone', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 640 })
  await page.goto('/?scene=still&voice=on&call=listening#/conversa/presente')
  await press(page, 'Ligar')
  for (const name of ['Microfone', 'Chamar', 'Desligar']) {
    const box = (await page.getByRole('button', { name, exact: true }).boundingBox())!
    expect(box.x, name).toBeGreaterThanOrEqual(0)
    expect(box.x + box.width, name).toBeLessThanOrEqual(320)
  }
})
