import { expect, test, type Page } from '@playwright/test'
import { faultless, problemsOf } from './problems'
import { card, dialog } from './regions'

const link = (open: string) => ({ open, side: 21, path: 'M0 0h7v7h-7zM14 0h7v7h-7zM0 14h7v7h-7z' })
const APK = 'https://exemplo.com/download/anarchy-bot.apk'
const BOTH = { android: link(APK), iphone: link('https://exemplo.com/casa') }

/** The devices of the settings, once what the server offers a phone came. */
async function devices(page: Page, said: object) {
  await page.route('**/app/android/install', (route) => route.fulfill({ json: said }))
  await Promise.all([page.waitForResponse('**/app/android/install'), page.goto('/?scene=still#/configuracoes/dispositivos')])
}

async function open(page: Page, said: object) {
  await devices(page, said)
  await expect(card(page, 'Instalar')).toBeVisible()
}

// An iPhone has no app to download: the card offers it none.
test.describe('on an iPhone', () => {
  test.use({ userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)' })
  test('no app of a phone is offered', async ({ page }) => {
    await devices(page, BOTH)
    await expect(card(page, 'Instalar')).toHaveCount(0)
  })
})

const offer = (page: Page) => card(page, 'Instalar').getByRole('button', { name: 'App do celular' })

// Nobody is asked for an address or a code: what the screen shows only opens where the app is installed.
test('on the computer, a camera opens where the app of each phone is installed', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, BOTH)
  await offer(page).click()
  const shown = dialog(page, 'App do celular')
  const picture = shown.getByRole('img', { name: 'Desenho que abre a página de instalar o app' })
  await expect(picture).toBeVisible()
  await expect(shown).toContainText('Depois de instalar, entre com a sua conta.')
  await expect(shown).not.toContainText(/exemplo\.com|código|endereço|parear|ligar/i)
  await shown.getByRole('radio', { name: 'iPhone' }).check()
  await expect(shown).toContainText('Depois de abrir, entre com a sua conta.')
  await expect(shown).not.toContainText(/Compartilhar|Tela de Início/)
  await expect(picture).toBeVisible()
  await faultless(page, problems)
})

test('on the phone the same place is a link that is touched, not a picture', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  const problems = problemsOf(page)
  await open(page, BOTH)
  await offer(page).click()
  const shown = dialog(page, 'App do celular')
  await expect(shown.getByRole('link', { name: 'Baixar o app' })).toHaveAttribute('href', APK)
  await expect(shown.getByRole('img')).toHaveCount(0)
  await faultless(page, problems)
})

test('with nothing for a phone to open, nothing is offered', async ({ page }) => {
  await devices(page, {})
  await expect(card(page, 'Instalar')).toHaveCount(0)
})

for (const theme of ['light', 'dark'] as const) {
  for (const [width, height] of [
    [1440, 900],
    [390, 844],
  ] as const) {
    test(`the app of the phone, ${theme} at ${width}`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: theme })
      await page.setViewportSize({ width, height })
      await open(page, BOTH)
      await offer(page).click()
      await expect(dialog(page, 'App do celular')).toBeVisible()
      await page.screenshot({ path: `shots/app-do-celular-${width}-${theme}.png` })
    })
  }
}
