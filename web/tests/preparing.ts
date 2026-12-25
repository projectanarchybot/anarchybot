/** The way through the preparing of a new server, shared by its tests and pictures. */
import { expect, type Page } from '@playwright/test'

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

/** Turns on what was marked at the third step, which asks for the code of the window. */
export async function turnOnHouse(page: Page): Promise<void> {
  await press(page, 'Ligar e continuar')
  const asked = page.getByRole('dialog', { name: 'Ligar no Wi-Fi de casa?' })
  await asked.getByRole('textbox', { name: 'Código da janela do programa' }).fill(WINDOW_CODE)
  await asked.getByRole('button', { name: 'Ligar' }).click()
}

/** Which of the steps to stop at, from 1, and after the five the server ready and the first bot. */
export async function toStep(page: Page, step: number): Promise<void> {
  const titles = ['Vamos preparar o seu servidor', 'Conecte a conta da IA', 'De onde você vai usar?', 'Traga o seu celular', 'Deixe ele se cuidar', 'Seu servidor está pronto', 'Crie o seu primeiro bot']
  const ways = [
    () => press(page, 'Continuar'),
    async () => {
      await connectAccount(page)
      await press(page, 'Continuar')
    },
    () => press(page, 'Continuar'),
    () => press(page, 'Fazer depois'),
    () => press(page, 'Terminar'),
    () => press(page, 'Criar meu primeiro bot'),
  ]
  for (const [index, title] of titles.slice(0, step).entries()) {
    await expect(heading(page, title)).toBeVisible()
    if (index < step - 1) await ways[index]!()
  }
}

export async function toFirstBot(page: Page): Promise<void> {
  await page.goto('/?scene=first')
  await toStep(page, 7)
}

/** Fills the form of the first bot, with a face, and makes it. */
export async function makeBot(page: Page, name: string): Promise<void> {
  await page.getByRole('textbox', { name: 'Nome' }).fill(name)
  await page.getByRole('radio', { name: 'Folha' }).check()
  await page.getByRole('radio', { name: 'Azul' }).check()
  await press(page, 'Criar bot')
}
