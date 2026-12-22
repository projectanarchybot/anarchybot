import { expect, test } from '@playwright/test'
import { problemsOf } from './problems'

test('a group is saved, chosen, changed and removed', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still#/nova')
  const dialog = page.getByRole('dialog', { name: 'Nova conversa' })
  const joining = dialog.getByRole('list', { name: 'Quem participa' }).getByRole('listitem')
  const chips = dialog.getByRole('group', { name: 'Grupos' })
  await expect(chips).toHaveCount(0)

  const saved = await joining.allInnerTexts()
  await dialog.getByRole('button', { name: 'Salvar como grupo' }).click()
  const naming = page.getByRole('dialog', { name: 'Salvar como grupo' })
  await naming.getByRole('textbox', { name: 'Nome' }).fill('Time do site')
  await naming.getByRole('button', { name: 'Salvar' }).click()
  const chip = chips.getByRole('button', { name: 'Time do site' })
  await expect(chip).toHaveAttribute('aria-pressed', 'true')

  await dialog.getByRole('combobox', { name: 'Adicionar agente' }).selectOption({ index: 1 })
  await expect(chip).toHaveAttribute('aria-pressed', 'false')
  await chip.click()
  await expect(joining).toHaveText(saved)

  await chips.getByRole('button', { name: 'Ver e mudar grupos' }).click()
  const all = page.getByRole('dialog', { name: 'Grupos' })
  await all.getByRole('button', { name: 'Mudar Time do site' }).click()
  const changing = page.getByRole('dialog', { name: 'Mudar Time do site' })
  await changing.getByRole('textbox', { name: 'Nome' }).fill('Atendimento')
  await changing.getByRole('button', { name: 'Salvar' }).click()
  await all.getByRole('button', { name: 'Apagar Atendimento' }).click()
  await page.getByRole('button', { name: 'Apagar grupo' }).click()
  await expect(all).toContainText('Nenhum grupo neste projeto.')
  expect(problems).toEqual([])
})
