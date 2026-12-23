import type { Locator } from '@playwright/test'

/** Chooses `bot` wherever the reading of a ready thing asks who does it, and accepts it. */
export async function putReady(dialog: Locator, bot: string): Promise<void> {
  for (const who of await dialog.getByRole('combobox').all()) await who.selectOption({ label: bot })
  await dialog.getByRole('button', { name: 'Aceitar' }).click()
}
