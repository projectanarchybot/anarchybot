import { expect, test, type Page } from '@playwright/test'

const name = (page: Page) => page.getByRole('textbox', { name: 'Nome' })
const inList = (page: Page, agent: string) => page.getByRole('link', { name: new RegExp(`^${agent} |${agent}$`) })
const save = (page: Page) => page.getByRole('button', { name: 'Salvar' }).click()

async function openNina(page: Page) {
  await page.goto('/?scene=still#/conversas')
  await page.getByRole('link', { name: 'Bots' }).click()
  await expect(name(page)).toHaveValue('Nina')
}

test('an agent is changed and saved', async ({ page }) => {
  await openNina(page)
  await name(page).fill('Ivo')
  await save(page)
  await expect(page.getByRole('alert')).toHaveText('Outro bot já usa este nome.')
  await name(page).fill('Nina Maria')
  await save(page)
  await expect(page.getByRole('alert')).toHaveText('Use só letras, números, - e _, sem espaços.')

  await name(page).fill('Bia')
  await page.getByRole('radio', { name: 'Codex' }).check()
  await expect(page.getByRole('combobox', { name: 'Modelo' })).toHaveValue('GPT-5.6')
  await page.getByRole('radio', { name: 'Escudo' }).check()
  await page.getByRole('radio', { name: 'Azul' }).check()
  await page.getByRole('radio', { name: 'Só lê' }).check()
  await page.getByRole('button', { name: 'Aumentar' }).click()
  await expect(page.getByRole('spinbutton', { name: 'Limite do mês' })).toHaveValue('25')
  await save(page)
  await expect(page.getByText('Salvo', { exact: true })).toBeVisible()
  await expect(inList(page, 'Bia')).toHaveAttribute('aria-current', 'page')
})

test('a new agent is made with the keyboard and appears in the list', async ({ page }) => {
  await openNina(page)
  await page.getByRole('link', { name: 'Novo bot' }).press('Enter')
  await expect(name(page)).toHaveValue('')
  await name(page).fill('Zeca')
  await name(page).press('Enter')
  await expect(inList(page, 'Zeca')).toHaveAttribute('aria-current', 'page')
  await expect(page).not.toHaveURL(/novo/)
  await expect(name(page)).toHaveValue('Zeca')
})

test('what was not saved is only lost when the person says so', async ({ page }) => {
  await openNina(page)
  await page.getByRole('textbox', { name: 'Função' }).fill('Outra')
  await inList(page, 'Tobias').click()
  const question = page.getByRole('dialog', { name: 'Descartar as mudanças?' })
  await expect(question.getByRole('button', { name: 'Continuar editando' })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(question).toHaveCount(0)
  await expect(page.getByRole('textbox', { name: 'Função' })).toHaveValue('Outra')
  await expect(page).toHaveURL(/agentes\/nina/)

  await page.goBack()
  await question.getByRole('button', { name: 'Descartar' }).click()
  await expect(question).toHaveCount(0)
  await expect(page.getByRole('heading', { level: 1, name: 'Pix cobrado em dobro' })).toBeVisible()
})

test('removing asks first', async ({ page }) => {
  await openNina(page)
  await page.getByRole('button', { name: 'Apagar' }).click()
  const question = page.getByRole('dialog', { name: 'Apagar Nina?' })
  await page.keyboard.press('Escape')
  await expect(question).toHaveCount(0)
  await page.getByRole('button', { name: 'Apagar' }).click()
  await question.getByRole('button', { name: 'Apagar Nina' }).click()
  await expect(inList(page, 'Nina')).toHaveCount(0)
  await expect(name(page)).toHaveValue('Ivo')
})

test('a name nobody has leads to a new agent with it', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  await page.getByRole('textbox', { name: 'Peça, anote ou pergunte' }).pressSequentially('@zeca')
  await page.keyboard.press('Tab')
  await page.getByRole('button', { name: 'Criar bot' }).press('Enter')
  await expect(name(page)).toHaveValue('zeca')
})

test('a ready bot is made where bots are made, with a first request written', async ({ page }) => {
  await page.goto('/?scene=still#/agentes/novo')
  await page.getByRole('button', { name: 'Usar Nico' }).click()
  const dialog = page.getByRole('dialog', { name: 'Nova conversa' })
  await expect(dialog.getByRole('textbox', { name: 'O que você precisa' })).toHaveValue('Montar um plano de estudo')
  await dialog.getByRole('button', { name: 'Cancelar' }).click()
  // Now in the team, it is not offered again.
  await page.goto('/?scene=still#/agentes/novo')
  await expect(page.getByRole('button', { name: 'Usar Lou' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Usar Nico' })).toHaveCount(0)
})

test('on the phone, the list and the form are one screen each', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=still#/apps')
  await page.getByRole('link', { name: 'Bots' }).click()
  await expect(name(page)).toHaveCount(0)
  await inList(page, 'Nina').click()
  await expect(name(page)).toHaveValue('Nina')
  await expect(inList(page, 'Tobias')).toHaveCount(0)
  await page.getByRole('link', { name: 'Voltar' }).click()
  await expect(inList(page, 'Tobias')).toBeVisible()
})
