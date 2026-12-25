import { expect, test, type Page } from '@playwright/test'

const title = (page: Page) => page.getByRole('textbox', { name: 'Título' })
const text = (page: Page) => page.getByRole('textbox', { name: 'Texto' })
const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()
// The column of the tree, which names the pages the text also links to.
const tree = (page: Page) => page.getByRole('navigation', { name: 'Páginas' })
const heading = (page: Page, name: string) => page.getByRole('heading', { level: 1, name })

async function open(page: Page) {
  await page.goto('/?scene=still#/conversas')
  await page.getByRole('link', { name: 'Apps' }).click()
  await page.getByRole('link', { name: 'Memória' }).click()
  await expect(heading(page, 'Como o pagamento funciona')).toBeVisible()
}

test('a link to a page nobody wrote offers to write it, and the page is changed and removed', async ({ page }) => {
  await open(page)
  await tree(page).getByRole('link', { name: /Publicar uma versão/ }).click()
  await page.getByRole('link', { name: /Criar a página Lista de conferência/ }).click()
  await expect(title(page)).toHaveValue('Lista de conferência')
  await text(page).fill('Conferir [[Regras do código]].')
  await press(page, 'Salvar')
  await expect(heading(page, 'Lista de conferência')).toBeVisible()
  await expect(tree(page).getByRole('link', { name: 'Lista de conferência' })).toHaveAttribute('aria-current', 'page')

  await press(page, 'Editar')
  await text(page).fill('Conferir tudo.')
  await press(page, 'Salvar')
  await expect(page.getByText('Conferir tudo.')).toBeVisible()

  await press(page, 'Editar')
  await press(page, 'Apagar')
  await page.getByRole('dialog').getByRole('button', { name: 'Apagar Lista de conferência' }).click()
  await expect(tree(page).getByRole('link', { name: 'Lista de conferência' })).toHaveCount(0)
})

test('a page that changed while being written shows the difference and loses nothing', async ({ page }) => {
  await open(page)
  await tree(page).getByRole('link', { name: /Publicar uma versão/ }).click()
  await press(page, 'Editar')
  await text(page).fill('O meu texto.')
  // Keeping the proposal changes the same page.
  await press(page, 'Guardar')
  await press(page, 'Salvar')
  await expect(page.getByRole('region', { name: /Diferença entre a página de agora/ })).toContainText('O meu texto.')
  await press(page, 'Guardar o meu')
  await expect(page.getByText('O meu texto.')).toBeVisible()
})

test('an earlier version comes back, the memory is searched and a note is deleted', async ({ page }) => {
  await open(page)
  await press(page, 'Versões')
  await page.getByRole('dialog').getByRole('button', { name: 'Restaurar' }).click()
  await expect(page.getByRole('heading', { name: 'Quando dá errado' })).toHaveCount(0)

  await page.getByRole('searchbox', { name: 'Procurar na memória' }).fill('sqlite')
  await page.getByRole('link', { name: /Por que SQLite/ }).click()
  await expect(heading(page, 'Por que SQLite')).toBeVisible()

  await page.getByRole('link', { name: /^Tobias \d/ }).click()
  await expect(page.getByRole('button', { name: 'Apagar nota' })).toHaveCount(2)
  await page.getByRole('button', { name: 'Apagar nota' }).first().click()
  await page.getByRole('dialog').getByRole('button', { name: 'Apagar' }).click()
  await expect(page.getByRole('button', { name: 'Apagar nota' })).toHaveCount(1)
})
