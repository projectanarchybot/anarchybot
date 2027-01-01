import { expect, test, type Page } from '@playwright/test'

const area = (page: Page, name: string) => page.getByRole('radiogroup', { name })
const deed = (page: Page, words: string) => page.getByRole('listitem', { name: words })

test('what a bot does without asking is chosen in its page and stays', async ({ page }) => {
  await page.goto('/?scene=still#/agentes/nina')
  await expect(area(page, 'Agenda').getByRole('radio', { name: 'Faz' })).toBeChecked()
  await expect(area(page, 'E-mail').getByRole('radio', { name: 'Prepara' })).toBeChecked()
  await expect(area(page, 'Arquivos').getByRole('radio', { name: 'Faz' })).toBeChecked()
  await expect(page.getByText('Desativado. Pagar é sempre com você')).toBeVisible()

  await area(page, 'E-mail').getByRole('radio', { name: 'Faz' }).check()
  await page.getByRole('radio', { name: 'Pergunta sempre' }).check()
  await expect(page.getByText('Com “Pergunta sempre” ou “Só olha”, “Faz” não vale.')).toBeVisible()
  await expect(area(page, 'E-mail').getByRole('radio', { name: 'Faz' })).toBeChecked()
  await expect(area(page, 'Arquivos').getByRole('radio', { name: 'Prepara' })).toBeChecked()

  const sites = page.getByRole('textbox', { name: 'Sites que pode abrir' })
  await sites.fill('example.com')
  await sites.blur()
  await expect(sites).toHaveValue('example.com')
})

test('a rule is written in one’s own words and removed', async ({ page }) => {
  await page.goto('/?scene=still#/configuracoes/permissoes')
  const rules = page.getByRole('region', { name: 'Regras para os bots' })
  const field = rules.getByRole('textbox')
  await field.fill('Pergunte antes de mexer nas fotos')
  await field.press('Enter')
  await expect(rules.getByText('Pergunte antes de mexer nas fotos')).toBeVisible()
  await expect(field).toHaveValue('')
  await rules.getByRole('button', { name: /nas fotos/ }).click()
  await expect(rules.getByText('Pergunte antes de mexer nas fotos')).toHaveCount(0)
})

test('what the bots did is taken back where it can be, and forgotten where it was learned', async ({ page }) => {
  await page.goto('/?scene=still#/configuracoes/permissoes')
  const card = page.getByRole('region', { name: 'O que fizeram' })
  await expect(deed(page, 'Enviou a resposta à escola')).toContainText('10:42, com sua aprovação')
  await expect(deed(page, 'Enviou a resposta à escola')).toContainText('Não volta')

  await deed(page, 'Anotou R$ 32,50 na padaria').getByRole('button', { name: 'Desfazer' }).click()
  await expect(deed(page, 'Anotou R$ 32,50 na padaria')).toContainText('Desfeito')
  await deed(page, 'Aprendeu que você quer respostas curtas').getByRole('button', { name: 'Esquecer' }).click()
  await expect(deed(page, 'Aprendeu que você quer respostas curtas')).toHaveCount(0)

  await card.getByRole('button', { name: 'Filtrar' }).click()
  await page.getByRole('button', { name: 'É possível desfazer' }).click()
  await expect(deed(page, 'Enviou a resposta à escola')).toHaveCount(0)
  await expect(deed(page, 'Arquivou 9 newsletters')).toBeVisible()
})

test('a sentence fills a new routine, which is seen before it is kept', async ({ page }) => {
  await page.goto('/?scene=still#/rotinas/nova')
  const sentence = page.getByRole('textbox', { name: 'O que você quer' })
  await sentence.fill('toda sexta me informe quanto gastei')
  await sentence.press('Enter')
  await expect(page.getByText('Toda sexta, às 18:00')).toBeVisible()
  // Enter wrote it, and saved nothing.
  await expect(page).toHaveURL(/rotinas\/nova/)
  await page.getByRole('button', { name: 'Usar', exact: true }).click()
  await expect(page.getByRole('textbox', { name: 'Nome da rotina' })).toHaveValue('Conta quanto você gastou na semana')
  await expect(page.getByRole('textbox', { name: 'O que fazer' })).toHaveValue('toda sexta me informe quanto gastei')
})

test('a sentence fills a new automation, still off', async ({ page }) => {
  await page.goto('/?scene=still#/automacoes/nova')
  const sentence = page.getByRole('textbox', { name: 'O que você quer' })
  await sentence.fill('quando chegar um arquivo, salve a nota')
  await sentence.press('Enter')
  await page.getByRole('button', { name: 'Usar', exact: true }).click()
  await expect(page.getByRole('textbox', { name: 'Nome da automação' })).toHaveValue('Guardar a nota')
  await expect(page.getByRole('switch', { name: 'Ativada' })).not.toBeChecked()
})

test('a request is allowed only while it lasts', async ({ page }) => {
  await page.goto('/?scene=still#/conversa/pix')
  await page.getByRole('button', { name: 'Só desta vez' }).click()
  await expect(page.getByRole('button', { name: 'Autorizado' })).toBeVisible()
})
