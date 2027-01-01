import { expect, test, type Page } from '@playwright/test'
import { faultless, problemsOf } from './problems'
import { card, dialog, programOptions } from './regions'

const PROGRAM = 'O programa'
const CHANGE = 'Mudar horário e tipo de versão'

async function openSettings(page: Page, state = '') {
  await page.goto(`/?scene=still${state && `&program=${state}`}#/configuracoes/servidor`)
  const program = card(page, PROGRAM)
  await expect(program).toContainText(/Versão( atual:)? 1\.4/)
  return program
}

test('the hour and the kind of versions are picked by the keyboard alone, and kept only when saved', async ({ page }) => {
  await openSettings(page)
  const program = await programOptions(page)
  await expect(program).toContainText('A qualquer hora, só as estáveis')
  const change = program.getByRole('button', { name: CHANGE })

  await change.focus()
  await page.keyboard.press('Enter')
  const form = dialog(page, 'Atualizações')
  await expect(form.getByRole('radiogroup', { name: 'Horário' }).getByRole('radio', { name: /A qualquer hora/ })).toBeChecked()
  await expect(form.getByRole('radiogroup', { name: 'Tipo de versão' }).getByRole('radio', { name: /Estável/ })).toBeChecked()
  await form.getByRole('radio', { name: /A qualquer hora/ }).focus()
  await page.keyboard.press('ArrowDown')
  await expect(form.getByRole('radio', { name: /Só de madrugada/ })).toBeChecked()
  await page.keyboard.press('Escape')
  await expect(form).toHaveCount(0)
  await expect(change).toBeFocused()
  await expect(program).toContainText('A qualquer hora, só as estáveis')

  await change.click()
  await form.getByRole('radio', { name: /Só de madrugada/ }).check()
  await form.getByRole('radio', { name: /Teste/ }).check()
  await form.getByRole('button', { name: 'Salvar' }).click()
  await expect(form).toHaveCount(0)
  await expect(program).toContainText('Só de madrugada, também as de teste')

  await change.click()
  await expect(form.getByRole('radio', { name: /Só de madrugada/ })).toBeChecked()
  await expect(form.getByRole('radio', { name: /Teste/ })).toBeChecked()
})

test('what changed is read of the running version, and of a newer one before taking it', async ({ page }) => {
  let program = await openSettings(page)
  let options = await programOptions(page)
  await options.getByRole('button', { name: 'O que mudou' }).click()
  const running = dialog(page, 'O que mudou na 1.4')
  await expect(running.getByRole('listitem')).toHaveCount(3)
  await expect(running).toContainText('Quem responde não precisa de conta.')
  await expect(running.getByRole('button', { name: 'Atualizar' })).toHaveCount(0)
  await running.getByRole('button', { name: 'Fechar' }).last().click()
  await expect(running).toHaveCount(0)

  program = await openSettings(page, 'new')
  await expect(program).toContainText('Versão 1.5 disponível')
  options = await programOptions(page)
  await options.getByRole('button', { name: 'O que mudou' }).click()
  const newer = dialog(page, 'O que mudou na 1.5')
  await newer.getByRole('button', { name: 'Agora não' }).click()
  await expect(newer).toHaveCount(0)
  await options.getByRole('button', { name: 'O que mudou' }).click()
  await newer.getByRole('button', { name: 'Atualizar' }).click()
  await expect(newer).toHaveCount(0)
})

test('a version that passed ill, or was stopped, is said on its row', async ({ page }) => {
  let program = await openSettings(page, 'back')
  await expect(program).toContainText('A 1.5 apresentou problema e o anarchy voltou para esta. Nada se perdeu')
  await expect(program).not.toContainText('Atualizado')
  await expect(program.getByRole('button', { name: 'Procurar' })).toBeVisible()

  program = await openSettings(page, 'apart')
  await expect(program).toContainText('O que foi escrito desde hoje, 9:12 ficou salvo à parte')

  program = await openSettings(page, 'stopped')
  await expect(program).toContainText('A 1.5 foi interrompida para correção. A próxima chega sozinha')
  await expect(program).toContainText('Atualizado')
})

test('where the program is changed only from outside, neither the hour nor what changed is shown', async ({ page }) => {
  const program = await openSettings(page, 'contained')

  await expect(program).toContainText('Quem administra o servidor atualiza o programa')
  const options = await programOptions(page)
  await expect(options.getByRole('button', { name: CHANGE })).toHaveCount(0)
  await expect(options.getByRole('button', { name: 'O que mudou' })).toHaveCount(0)
})

test('it is all said in English too, without a thing a screen reader trips on', async ({ browser }) => {
  // A context of its own, which the look at what a screen reader trips on takes.
  const context = await browser.newContext({ locale: 'en-US', viewport: { width: 390, height: 844 } })
  const page = await context.newPage()
  const problems = problemsOf(page)
  await page.goto('/?scene=still&program=new#/configuracoes/servidor')
  const program = card(page, 'The program')

  const behind = program.getByRole('button', { name: /^Version/ })
  await behind.click()
  const options = dialog(page, 'Program options')
  await options.getByRole('button', { name: 'Change the time and kind of version' }).click()
  await expect(dialog(page, 'Updates').getByRole('radio', { name: /Only at night/ })).toBeVisible()
  await faultless(page, problems)
  await page.keyboard.press('Escape')

  await options.getByRole('button', { name: 'What changed' }).click()
  await expect(dialog(page, 'What changed in 1.5')).toContainText('A form by link')
  await faultless(page, problems)
  await context.close()
})
