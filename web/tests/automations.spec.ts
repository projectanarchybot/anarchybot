import { expect, test, type Page } from '@playwright/test'
import { inList, pick } from './listed'
import { photographed } from './photos'

const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()
const title = (page: Page) => page.getByRole('textbox', { name: 'Nome da automação' })

async function open(page: Page) {
  await page.goto('/?scene=day#/conversas')
  await page.getByRole('link', { name: 'Automações' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Automações' })).toBeVisible()
}

test('an automation is made from an example, saved, tested and removed', async ({ page }) => {
  await open(page)
  await press(page, 'Usar Marcam uma reunião')
  await expect(title(page)).toHaveValue('Marcam uma reunião')
  // An example chooses no bot: the person does.
  const who = page.getByRole('combobox', { name: 'Bot', exact: true })
  await expect(page.getByRole('button', { name: 'Salvar', exact: true })).toBeDisabled()
  await expect(who).toHaveValue('')
  await who.selectOption({ index: 1 })
  await press(page, 'Salvar')
  await expect(inList(page, 'Marcam uma reunião')).toHaveAttribute('aria-current', 'page')

  await press(page, 'Testar')
  await expect(page.getByRole('link', { name: 'Ver', exact: true })).toBeVisible()

  await press(page, 'Mais sobre Quando')
  await press(page, 'Apagar automação')
  await page.getByRole('dialog').getByRole('button', { name: 'Apagar automação' }).click()
  await expect(inList(page, 'Marcam uma reunião')).toHaveCount(0)
})

test('the words of the sentence are changed and kept', async ({ page }) => {
  await open(page)
  await pick(page, 'Chega e-mail da escola')
  await page.getByRole('textbox', { name: 'De quem' }).fill('Direção')
  await press(page, 'Outro bot')
  await page.getByRole('textbox', { name: 'O que o bot faz' }).nth(1).fill('anota na agenda')
  await press(page, 'Salvar')
  await pick(page, 'Mando foto de um recibo')
  await pick(page, 'Chega e-mail da escola')
  await expect(page.getByRole('textbox', { name: 'De quem' })).toHaveValue('Direção')
  await expect(page.getByRole('textbox', { name: 'O que o bot faz' }).nth(1)).toHaveValue('anota na agenda')
})

test('an automation is turned off in the list, and a proposal is accepted', async ({ page }) => {
  await open(page)
  const on = page.getByRole('switch', { name: 'Ativar Mando foto de um recibo' })
  await on.click()
  await expect(on).not.toBeChecked()

  await pick(page, 'Lembrar do que atrasou')
  await expect(page.getByText('Ao ativar, a rotina “Contas que vencem” é interrompida.')).toBeVisible()
  await press(page, 'Ativar')
  await expect(page.getByRole('switch', { name: 'Ativar Lembrar do que atrasou' })).toBeChecked()
})

test('why the last time did not work is said', async ({ page }) => {
  await open(page)
  await pick(page, 'Chega e-mail da escola')
  await page.getByRole('button', { name: /Executada 12 vezes/ }).click()
  await expect(page.getByRole('dialog', { name: 'Últimas vezes' })).toContainText('O limite de uso foi atingido')
})

test('what sets it off is chosen among many, and one run can stand for many', async ({ page }) => {
  await open(page)
  await pick(page, 'Chega e-mail da escola')
  await press(page, 'O que acontece: e-mail')
  await press(page, 'Uma página mudar')
  await expect(page.getByRole('combobox', { name: 'O que é vigiado' })).toBeVisible()
  await press(page, 'Mais sobre Quando')
  await press(page, 'Agrupar vários em um')
  await page.getByRole('combobox', { name: 'Esperar' }).selectOption('day')
  await press(page, 'Salvar')
  await pick(page, 'Mando foto de um recibo')
  await pick(page, 'Chega e-mail da escola')
  await expect(page.getByRole('combobox', { name: 'Esperar' })).toHaveValue('day')
  await press(page, 'Mais sobre Agrupar')
  await press(page, 'Não agrupar')
  await press(page, 'Salvar')
  await pick(page, 'Mando foto de um recibo')
  await pick(page, 'Chega e-mail da escola')
  await expect(page.getByRole('combobox', { name: 'O que é vigiado' })).toBeVisible()
  await expect(page.getByRole('combobox', { name: 'Esperar' })).toHaveCount(0)
})

test('what did not happen is waited for by a day', async ({ page }) => {
  await open(page)
  await pick(page, 'Chega e-mail da escola')
  await press(page, 'Mais sobre Quando')
  await press(page, 'Se não acontecer')
  const until = page.getByRole('combobox', { name: 'Até quando' })
  await expect(until).toHaveValue('month:5')
  await expect(page.getByRole('listitem').filter({ has: until })).toContainText('Não chegar um')
  await expect(page.getByRole('button', { name: 'Uma condição' })).toHaveCount(0)
})

test('what it would have done with what already happened is shown', async ({ page }) => {
  await open(page)
  await pick(page, 'Chega e-mail da escola')
  await press(page, 'Ver com o que já passou')
  const past = page.getByRole('dialog', { name: 'Nos últimos 30 dias' })
  await expect(past).toContainText('Teria sido executada 14 vezes')
  await expect(past.getByRole('listitem')).toHaveCount(3)
  await past.getByRole('button', { name: 'Ver as 14' }).click()
  await expect(past.getByRole('listitem')).toHaveCount(14)
  await past.getByRole('button', { name: 'Mudar a condição' }).click()
  await expect(past).toHaveCount(0)
})

test('one time is taken back, after what does not come back is said', async ({ page }) => {
  await open(page)
  await pick(page, 'Mando foto de um recibo')
  await page.getByRole('button', { name: /Executada 3 vezes/ }).click()
  const runs = page.getByRole('dialog', { name: 'Últimas vezes' })
  await expect(runs).toContainText('Anotou R$ 84,90')
  await expect(runs).toContainText('Desfeita por você')
  await runs.getByRole('button', { name: 'Desfazer' }).first().click()
  const question = page.getByRole('dialog', { name: /Desfazer a de/ })
  await expect(question).toContainText('Sai o gasto de R$ 84,90')
  await expect(question).toContainText('O e-mail “Recibo do mercado” já foi enviado e não volta.')
  await question.getByRole('button', { name: 'Desfazer' }).click()
  await expect(question).toHaveCount(0)
  await expect(runs.getByRole('button', { name: 'Desfazer' })).toHaveCount(1)
})

test('what was not saved is only lost when the person says so', async ({ page }) => {
  await open(page)
  await pick(page, 'Chega e-mail da escola')
  await title(page).fill('Outro nome')
  await inList(page, 'Mando foto de um recibo').click()
  const question = page.getByRole('dialog', { name: 'Descartar as mudanças?' })
  await question.getByRole('button', { name: 'Continuar editando' }).click()
  await expect(title(page)).toHaveValue('Outro nome')
})

test('on a phone an automation opens on a screen of its own', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=day#/automacoes')
  await pick(page, 'Chove na hora de sair')
  await expect(title(page)).toHaveValue('Chove na hora de sair')
  await expect(page.getByRole('heading', { level: 1, name: 'Automações' })).toHaveCount(0)
  await page.getByRole('link', { name: 'Voltar' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Automações' })).toBeVisible()
})

async function quiet(page: Page) {
  // A phone has no sidebar to go by.
  await page.goto('/?scene=day#/automacoes')
  await pick(page, 'Chega e-mail da escola')
  await press(page, 'O que acontece: e-mail')
  await press(page, 'Uma conversa ficar quieta')
}

test('a conversation gone quiet is waited for, an hour unless another time is picked', async ({ page }) => {
  await quiet(page)
  const after = page.locator('select').filter({ has: page.getByRole('option', { name: '15 minutos' }) })
  await expect(after).toHaveValue('60')
  await after.selectOption('15')
  await press(page, 'Salvar')
  await pick(page, 'Mando foto de um recibo')
  await pick(page, 'Chega e-mail da escola')
  await expect(after).toHaveValue('15')
})

photographed('an automation of a quiet conversation', 'automation-quiet', quiet)

async function noticed(page: Page) {
  // A phone has no sidebar to go by.
  await page.goto('/?scene=day#/automacoes')
  await pick(page, 'Chega e-mail da escola')
  await press(page, 'O que acontece: e-mail')
  await press(page, 'Chegar um aviso do celular')
}

test('a notice of the phone starts one, of an app named by hand', async ({ page }) => {
  await noticed(page)
  await page.getByRole('textbox', { name: 'App', exact: true }).fill('Escola')
  await press(page, 'Salvar')
  await pick(page, 'Mando foto de um recibo')
  await pick(page, 'Chega e-mail da escola')
  await expect(page.getByRole('textbox', { name: 'App', exact: true })).toHaveValue('Escola')
})

photographed('an automation of a notice of the phone', 'automation-notice', noticed)
