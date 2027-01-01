import { expect, test, type Page } from '@playwright/test'
import { composer, say } from './steer'

const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()
const said = (page: Page, text: string) => page.getByText(text, { exact: true })
const part = (page: Page, name: string) => page.getByRole('radio', { name }).check()
const menu = (page: Page, text: string) => press(page, `Corrigir ou esquecer: ${text}`)

async function open(page: Page) {
  await page.goto('/?scene=still#/conversas')
  await page.getByRole('link', { name: 'Apps' }).click()
  await page.getByRole('link', { name: 'Sobre você' }).click()
  await expect(said(page, 'Mora em Recife')).toBeVisible()
}

test('a sentence is confirmed, kept at hand, corrected, forgotten and brought back', async ({ page }) => {
  await open(page)
  await press(page, 'Correto')
  await expect(said(page, 'Suposto')).toHaveCount(0)

  await menu(page, 'Mora em Recife')
  await press(page, 'Lembrar sempre')
  await expect(page.getByRole('button', { name: 'Lembrar sempre, ligado: Mora em Recife' })).toHaveAttribute('aria-pressed', 'true')

  await menu(page, 'Mora em Recife')
  await press(page, 'Corrigir')
  const dialog = page.getByRole('dialog', { name: 'Corrigir' })
  await expect(dialog.getByText('Antes: Morava em Santos')).toBeVisible()
  await expect(dialog.getByRole('switch', { name: 'Lembrar sempre' })).toBeChecked()
  await dialog.getByRole('textbox', { name: 'Frase' }).fill('Mora em Olinda')
  await dialog.getByRole('button', { name: 'Salvar' }).click()
  await expect(dialog).toHaveCount(0)
  await expect(page.getByText(/^Antes: Mora em Recife, até /)).toBeVisible()

  await menu(page, 'Mora em Olinda')
  await press(page, 'Esquecer')
  await expect(said(page, 'Mora em Olinda')).toHaveCount(0)
  await press(page, 'Desfazer')
  await expect(said(page, 'Mora em Olinda')).toBeVisible()

  await menu(page, 'Prefere hotel perto da praia')
  await press(page, 'Ver a conversa')
  await expect(page).toHaveURL(/#\/conversa\/viagem/)
})

test('the memory is tidied as often as chosen', async ({ page }) => {
  await open(page)
  await press(page, 'Mais')
  await press(page, 'Organizar a memória')
  const dialog = page.getByRole('dialog', { name: 'Organizar a memória' })
  await expect(dialog.getByRole('radio', { name: 'Toda semana' })).toBeChecked()
  await dialog.getByRole('radio', { name: 'Todo mês' }).check()
  await press(page, 'Salvar')
  await expect(dialog).toHaveCount(0)

  await press(page, 'Mais')
  await press(page, 'Organizar a memória')
  await expect(dialog.getByRole('radio', { name: 'Todo mês' })).toBeChecked()
})

test('what is known is searched, and what faded comes back', async ({ page }) => {
  await open(page)
  // The menu has a search of its own, of everything.
  const search = page.getByRole('main').getByRole('button', { name: 'Buscar', exact: true })
  await search.click()
  await page.getByRole('searchbox', { name: 'Procurar no que os bots sabem' }).fill('amendoim')
  await expect(said(page, 'Théo é seu filho e tem alergia a amendoim')).toBeVisible()
  await expect(said(page, 'Mora em Recife')).toHaveCount(0)
  await page.getByRole('searchbox', { name: 'Procurar no que os bots sabem' }).fill('violao')
  await expect(said(page, 'Queria aprender violão')).toBeVisible()
  await search.click()

  await part(page, 'Esquecidas')
  await press(page, 'Restaurar: Queria aprender violão')
  await expect(said(page, 'Queria aprender violão')).toHaveCount(0)
  await part(page, 'O que sabem')
  await expect(said(page, 'Queria aprender violão')).toBeVisible()
})

test('what waits beside is answered once', async ({ page }) => {
  await page.goto('/?scene=day#/sobre')
  await press(page, 'Pode')
  await expect(page.getByRole('heading', { name: 'Posso registrar isto?' })).toHaveCount(0)
  await expect(said(page, 'Você troca o café por chá depois das 16:00.')).toBeVisible()
  await page.getByRole('button', { name: /Reunião só de manhã/ }).click()
  await expect(page.getByRole('heading', { name: 'Qual das duas vale?' })).toHaveCount(0)
  await expect(said(page, 'Reunião só de manhã')).toBeVisible()

  await open(page)
  await press(page, 'Juntar')
  await expect(page.getByRole('heading', { name: 'Juntar estas duas?' })).toHaveCount(0)
  await expect(said(page, 'Prefere respostas curtas e diretas')).toBeVisible()
})

test('what came from elsewhere is reviewed before it is kept', async ({ page }) => {
  await open(page)
  await press(page, 'Trazer de outro lugar')
  await page.getByRole('textbox', { name: 'Cole o texto' }).fill('- Tem um cachorro, o Bento\n- Estuda à noite\n- Gosta de textos longos')
  await press(page, 'Ler')
  const review = page.getByRole('dialog', { name: 'O que veio' })
  await review.getByRole('checkbox', { name: 'Guardar: Gosta de textos longos' }).uncheck()
  await review.getByRole('button', { name: 'Guardar 2' }).click()
  await expect(review).toHaveCount(0)
  await expect(said(page, 'Tem um cachorro, o Bento')).toBeVisible()
  await expect(said(page, 'Gosta de textos longos')).toHaveCount(0)
})

test('a number shows only while asked for, and a file is kept', async ({ page }) => {
  await open(page)
  await part(page, 'Documentos')
  await expect(said(page, 'Número termina em 1234')).toBeVisible()
  await press(page, 'Mostrar o número de Identidade')
  await expect(said(page, 'Número 00.000.001-234')).toBeVisible()
  await part(page, 'O que sabem')
  await part(page, 'Documentos')
  await expect(said(page, 'Número termina em 1234')).toBeVisible()

  await page.locator('input[type=file]').setInputFiles({ name: 'passagem.pdf', mimeType: 'application/pdf', buffer: Buffer.alloc(3000) })
  await expect(said(page, 'passagem')).toBeVisible()
  await expect(page.getByRole('link', { name: /passagem/ })).toHaveAttribute('href', /^\/documents\//)
})

test('a conversation that keeps nothing is in no list and goes when ended', async ({ page }) => {
  await open(page)
  await press(page, 'Começar uma')
  await expect(page.getByRole('heading', { name: 'Sem memória' })).toBeVisible()
  await expect(page.getByText('O provedor de IA ainda pode manter uma cópia por um tempo, conforme as regras dele.')).toBeVisible()
  await say(page, 'Que presente posso dar?')
  await expect(page.locator('article')).toHaveCount(2)
  await expect(composer(page)).toBeVisible()
  await expect(page.getByRole('link', { name: /Que presente/ })).toHaveCount(0)
  await press(page, 'Encerrar')
  await expect(page).toHaveURL(/#\/conversas/)
  await expect(said(page, 'Que presente posso dar?')).toHaveCount(0)
})

test('who only reads is shown the pages, and nothing of what is known', async ({ page }) => {
  await page.goto('/?scene=viewer#/sobre')
  await expect(page.getByRole('heading', { name: 'Como o pagamento funciona' })).toBeVisible()
  await expect(said(page, 'Mora em Recife')).toHaveCount(0)
})
