import { expect, test, type Page } from '@playwright/test'
import { botCard } from './arranged'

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
  await botCard(page, 'Ivo').click()
  await expect(skill).not.toBeChecked()
  await botCard(page, 'Nina').click()
  await expect(skill).toBeChecked()
})

test('what a look over them found is settled one by one, and joining shows the text first', async ({ page }) => {
  await page.goto('/?scene=tidy#/skills')
  await expect(title(page, 'Nenhum bot usa')).toBeVisible()

  await press(page, 'Juntar')
  await expect(title(page, 'Unir as duas')).toBeVisible()
  await press(page, 'Voltar')
  await press(page, 'Juntar')
  await press(page, 'Guardar')
  await expect(card(page, 'Escrever documentação')).toHaveCount(0)
  await expect(card(page, 'Tela nova')).toContainText('Versão 8')

  await press(page, 'Remover')
  await expect(card(page, 'Publicar versão')).toHaveCount(0)
  await expect(title(page, 'Nenhum bot usa')).toHaveCount(0)
})

const quote = '/?scene=quote#/skills/orcamento'

test('a change is tried on the examples before it is used', async ({ page }) => {
  await page.goto(quote)
  await expect(page.getByText('O teste refaz 2 exemplos. Custa cerca de US$ 0,04 e nada é enviado.')).toBeVisible()
  await press(page, 'Testar antes')
  const dialog = page.getByRole('dialog')
  await expect(dialog.getByText('Exemplo 1 de 2')).toBeVisible()
  await expect(dialog.getByRole('region', { name: 'Com a mudança' })).toContainText('Preço válido até 31 de dezembro.')
  await expect(dialog.getByText('Diferente')).toBeVisible()
  await press(page, 'Próximo')
  await expect(dialog.getByText('Exemplo 2 de 2')).toBeVisible()
  await press(page, 'Usar a nova')
  await expect(page.getByRole('heading', { name: 'Ivo sugere uma melhoria' })).toHaveCount(0)
  await expect(card(page, 'Orçamento para cliente')).toContainText('Versão 3')
})

test('an example is written and taken out', async ({ page }) => {
  await page.goto(quote)
  await press(page, 'Guardar um exemplo')
  await field(page, 'O que se pede ao bot').fill('Orçamento de um almoço')
  await press(page, 'Guardar')
  const examples = page.getByRole('region', { name: 'Exemplos' })
  await expect(examples.getByRole('listitem')).toHaveCount(3)
  await press(page, 'Mais sobre Orçamento de um almoço')
  await press(page, 'Remover')
  await expect(examples.getByRole('listitem')).toHaveCount(2)
})

test('a file goes with a skill and is taken out of it', async ({ page }) => {
  await page.goto(`${quote}/mudar`)
  const files = page.getByRole('region', { name: 'Anexos' })
  await expect(files.getByRole('listitem')).toHaveCount(2)
  await files.locator('input[type="file"]').setInputFiles({ name: 'Sabores.csv', mimeType: 'text/csv', buffer: Buffer.from('sabor;preco') })
  await expect(files.getByRole('listitem').filter({ hasText: 'Sabores.csv' })).toContainText('O bot só consulta')
  await press(page, 'Remover Modelo de orçamento.docx')
  await expect(files.getByRole('listitem')).toHaveCount(2)
})
