import { expect, type Page } from '@playwright/test'

/** The settings of what happens when an account runs low, changed as a person does, for the demo and the real server. */
export const tightCard = (page: Page) => page.getByRole('region', { name: 'Quando uma conta atinge o limite' })

export const limitCard = (page: Page) => page.getByRole('region', { name: 'Limite de todos' })

export const limitForDay = (page: Page) => page.getByRole('spinbutton', { name: 'Limite por dia, em US$' })

export async function keepThirty(page: Page): Promise<void> {
  await tightCard(page).getByRole('button', { name: 'Mudar a parte guardada' }).click()
  const keeping = page.getByRole('dialog', { name: 'Guardar para você' })
  await keeping.getByRole('radio', { name: '30%' }).check()
  await keeping.getByRole('button', { name: 'Salvar' }).click()
  await expect(tightCard(page)).toContainText('30% de cada limite')
}

export async function openLimit(page: Page): Promise<void> {
  await limitCard(page).getByRole('button', { name: 'Mudar limite' }).click()
}

/** Changes the limit of the day in the window that is open, and closes it. */
export async function saveForDay(page: Page, value: string): Promise<void> {
  await limitForDay(page).fill(value)
  await limitForDay(page).press('Enter')
  await expect(limitForDay(page)).toHaveCount(0)
}
