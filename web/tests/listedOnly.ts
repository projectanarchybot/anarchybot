import { expect, type Page } from '@playwright/test'

/** The panel of a task, as who was only added to it finds it: to hand in, and nothing to change. */
export async function offersOnlyToHandIn(page: Page): Promise<void> {
  const panel = page.getByRole('complementary', { name: 'Tarefa escolhida' })
  await expect(panel.getByRole('button', { name: 'Entregar' })).toBeVisible()
  await expect(panel.getByText('Pressa', { exact: true })).toBeVisible()
  await expect(panel.getByRole('radio')).toHaveCount(0)
  await expect(panel.getByRole('button', { name: 'Nova parte' })).toHaveCount(0)
  await expect(panel.getByRole('combobox', { name: 'Quem faz' })).toBeDisabled()
}
