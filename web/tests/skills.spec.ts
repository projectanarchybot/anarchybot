import { expect, test, type Page } from '@playwright/test'

const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()
const field = (page: Page, name: string) => page.getByRole('textbox', { name, exact: true })
const card = (page: Page, name: string) => page.getByRole('link', { name: new RegExp(`^${name}`) })
const title = (page: Page, name: string) => page.getByRole('heading', { name, exact: true })

async function open(page: Page) {
  await page.goto('/?scene=still#/conversas')
  await page.getByRole('link', { name: 'Bots' }).click()
  await page.getByRole('radio', { name: /^Skills/ }).check()
  await expect(title(page, 'Skills')).toBeVisible()
}

test('a suggestion is accepted as a new version, and going back makes another one', async ({ page }) => {
  await open(page)
  await card(page, 'Testar pagamento').click()
  await expect(page.getByText('Usada 23 vezes')).toBeVisible()
  await expect(page.getByRole('region', { name: 'O que muda com a sugestão' })).toContainText('Rode todos, mesmo com erro')

  await press(page, 'Aceitar')
  await expect(page.getByRole('heading', { name: 'Ivo sugere uma melhoria' })).toHaveCount(0)
  await expect(card(page, 'Testar pagamento')).toContainText('Versão 5')

  await press(page, 'Voltar para a versão 4')
  await expect(card(page, 'Testar pagamento')).toContainText('Versão 6')
})

test('a skill is written, given to an agent, changed and removed', async ({ page }) => {
  await open(page)
  await press(page, 'Nova skill')
  await field(page, 'Nome').fill('Revisar texto')
  await field(page, 'Para que serve, em uma linha').fill('Lê e corta o que sobra.')
  await field(page, 'Texto').fill('Corte o que não muda nada.')
  await page.getByRole('switch', { name: /Dora/ }).check()
  await press(page, 'Salvar')
  await expect(card(page, 'Revisar texto')).toContainText('Dora')

  await press(page, 'Abrir skill')
  await expect(page.getByText('Corte o que não muda nada.')).toBeVisible()
  await press(page, 'Apagar')
  await page.getByRole('dialog').getByRole('button', { name: 'Apagar Revisar texto' }).click()
  await expect(card(page, 'Revisar texto')).toHaveCount(0)
})

test('a suggestion is changed before it is accepted, and another is refused', async ({ page }) => {
  await open(page)
  await card(page, 'Testar pagamento').click()
  await press(page, 'Mudar')
  await field(page, 'Texto').fill('Rode tudo.')
  await press(page, 'Salvar')
  await expect(card(page, 'Testar pagamento')).toContainText('Versão 5')
  await expect(page.getByRole('heading', { name: 'Ivo sugere uma melhoria' })).toHaveCount(0)

  // Loaded again, the demo starts over.
  await page.reload()
  await press(page, 'Recusar')
  await expect(page.getByRole('heading', { name: 'Ivo sugere uma melhoria' })).toHaveCount(0)
  await expect(card(page, 'Testar pagamento')).toContainText('Versão 4')
})

test('the skills of a folder are listed and the chosen ones come in', async ({ page }) => {
  await open(page)
  await press(page, 'Importar skills')
  await press(page, 'Procurar')
  const dialog = page.getByRole('dialog')
  await expect(dialog.getByText('2 outros arquivos ignorados')).toBeVisible()
  await expect(dialog.getByRole('checkbox', { name: /Falta o nome/ })).toBeDisabled()
  await press(page, 'Importar 1 skill')
  await expect(card(page, 'Revisar mudança')).toBeVisible()
})

test('the skills of an agent are chosen in its profile too', async ({ page }) => {
  await page.goto('/?scene=still#/agentes/nina')
  const skill = page.getByRole('switch', { name: /Tela nova/ })
  await expect(skill).not.toBeChecked()
  await skill.check()
  await press(page, 'Salvar')
  await page.getByRole('link', { name: /Ivo/ }).click()
  await expect(skill).not.toBeChecked()
  await page.getByRole('link', { name: /Nina/ }).click()
  await expect(skill).toBeChecked()
})

test('what a look over them found is settled one by one, and joining shows the text first', async ({ page }) => {
  await page.goto('/?scene=tidy#/skills')
  await expect(title(page, 'Nenhum bot usa')).toBeVisible()

  await press(page, 'Juntar')
  await expect(title(page, 'As duas em uma')).toBeVisible()
  await press(page, 'Voltar')
  await press(page, 'Juntar')
  await press(page, 'Guardar')
  await expect(card(page, 'Escrever documentação')).toHaveCount(0)
  await expect(card(page, 'Tela nova')).toContainText('Versão 8')

  await press(page, 'Tirar')
  await expect(card(page, 'Publicar versão')).toHaveCount(0)
  await expect(title(page, 'Nenhum bot usa')).toHaveCount(0)
})
