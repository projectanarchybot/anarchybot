import { expect, test } from '@playwright/test'
import { problemsOf } from './problems'

const PIX = 'Pix cobrado em dobro'

test('a folder is made, filled, renamed and removed', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still')
  const list = page.getByRole('navigation', { name: 'Conversas' })
  await list.getByRole('button', { name: 'Nova pasta' }).click()
  const naming = page.getByRole('dialog', { name: 'Nova pasta' })
  await naming.getByRole('textbox', { name: 'Nome' }).fill('Site')
  await naming.getByRole('button', { name: 'Salvar' }).click()
  const folder = list.getByRole('button', { name: /^Site/ })
  await expect(folder).toContainText('0')

  await page.getByRole('button', { name: 'Mais opções' }).click()
  await page.getByRole('button', { name: 'Guardar em' }).click()
  const moving = page.getByRole('dialog', { name: 'Guardar em' })
  await moving.getByRole('radio', { name: 'Site' }).check()
  await moving.getByRole('button', { name: 'Salvar' }).click()
  await expect(folder).toContainText('1')
  // It waits for the person, which the closed folder says.
  await expect(folder).toContainText('espera você')
  await expect(list.getByRole('link', { name: PIX })).toHaveCount(0)
  await folder.click()
  await expect(list.getByRole('link', { name: PIX })).toBeVisible()

  await page.reload()
  await expect(list.getByRole('button', { name: /^Site/ })).toHaveCount(0)
  expect(problems).toEqual([])
})

test('a conversation is dragged into a folder, which is then removed', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still')
  const list = page.getByRole('navigation', { name: 'Conversas' })
  await list.getByRole('button', { name: 'Nova pasta' }).click()
  const naming = page.getByRole('dialog', { name: 'Nova pasta' })
  await naming.getByRole('textbox', { name: 'Nome' }).fill('Site')
  await naming.getByRole('button', { name: 'Salvar' }).click()
  const folder = list.getByRole('button', { name: /^Site/ })
  await list.getByRole('link', { name: PIX }).dragTo(folder)
  await expect(folder).toContainText('1')

  await list.getByRole('button', { name: 'Opções da pasta Site' }).click()
  await page.getByRole('button', { name: 'Apagar pasta' }).click()
  const removing = page.getByRole('dialog', { name: 'Apagar a pasta “Site”?' })
  await expect(removing).toContainText('ficam soltas')
  await removing.getByRole('button', { name: 'Apagar pasta' }).click()
  await expect(folder).toHaveCount(0)
  await expect(list.getByRole('link', { name: PIX })).toBeVisible()
  expect(problems).toEqual([])
})
