/** The way through the preparing of a new server, shared by its tests and pictures. */
import { expect, type Page } from '@playwright/test'

/** The code of the window, asked before what opens or starts something. */
export const WINDOW_CODE = '482917'

export const heading = (page: Page, name: string) => page.getByRole('heading', { name })
/** Once it is no longer busy with the step before: pressed again meanwhile, it does nothing. */
export const press = (page: Page, name: string) =>
  page.getByRole('button', { name, exact: true }).and(page.locator(':not([aria-busy="true"])')).click()

export async function connectAccount(page: Page): Promise<void> {
  const signIn = page.getByRole('button', { name: 'Entrar no Claude' })
  const connected = page.getByText('Conectado com a sua conta').first()
  // A computer may already be signed in, as the one of a real server.
  await expect(signIn.or(connected).first()).toBeVisible()
  if (await signIn.isVisible()) await signIn.click()
  await expect(connected).toBeVisible()
}

export const ACCOUNT = 'Conecte um provedor de IA'
export const FIRST_BOT = 'Crie o seu primeiro bot'

/** Answers the first question, when it is asked, and stops at the first bot. */
export async function pastAccount(page: Page): Promise<void> {
  const account = heading(page, ACCOUNT)
  const bot = heading(page, FIRST_BOT)
  await expect(account.or(bot)).toBeVisible()
  // Whoever has an account already is not asked.
  if (await account.isVisible()) {
    await connectAccount(page)
    await press(page, 'Continuar')
  }
  await expect(bot).toBeVisible()
}

export async function toFirstBot(page: Page): Promise<void> {
  await page.goto('/?scene=first')
  await pastAccount(page)
}

/** Fills the form of the first bot, with a face, and makes it. */
export async function makeBot(page: Page, name: string): Promise<void> {
  await page.getByRole('textbox', { name: 'Nome' }).fill(name)
  await page.getByRole('radio', { name: 'Folha' }).check()
  await page.getByRole('radio', { name: 'Azul' }).check()
  await press(page, 'Criar bot')
}
