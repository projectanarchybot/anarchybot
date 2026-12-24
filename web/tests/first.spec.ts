import { expect, test, type Locator, type Page } from '@playwright/test'
import { connectAccount, heading, press, toFirstBot, toStep, turnOnHouse } from './preparing'

const main = (page: Page) => page.getByRole('main')

test('a new server is prepared in five steps, and its first bot is made from nothing', async ({ page }) => {
  await page.goto('/?scene=first')
  await expect(heading(page, 'Vamos preparar o seu servidor')).toBeVisible()
  await expect(main(page)).toContainText('Servidor, passo 1 de 5')
  await expect(main(page)).toContainText('Linux, 16 GB de memória, 66 GB livres')
  await expect(page.getByRole('button', { name: 'Instalar o Codex' })).toBeVisible()
  await press(page, 'Continuar')

  await expect(heading(page, 'Conecte a conta da IA')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Continuar' })).toBeDisabled()
  await connectAccount(page)
  await press(page, 'Continuar')

  await expect(heading(page, 'De onde você vai usar?')).toBeVisible()
  await page.getByRole('checkbox', { name: 'No Wi-Fi de casa' }).check()
  await expect(main(page)).toContainText('http://192.168.0.10:4317')
  await turnOnHouse(page)

  await expect(heading(page, 'Traga o seu celular')).toBeVisible()
  await expect(main(page)).toContainText('Abra 192.168.0.10:4317 e ponha o código')
  await expect(main(page)).toContainText('Celular da Marina')
  await press(page, 'Continuar')

  await expect(heading(page, 'Deixe ele se cuidar')).toBeVisible()
  await expect(page.getByRole('switch', { name: 'Começar junto com o computador' })).toBeChecked()
  await expect(page.getByRole('switch', { name: 'Guardar uma cópia por dia' })).toBeChecked()
  await page.getByRole('switch', { name: 'Guardar uma cópia por dia' }).click()
  await expect(page.getByRole('switch', { name: 'Guardar uma cópia por dia' })).not.toBeChecked()
  await press(page, 'Terminar')

  await expect(heading(page, 'Seu servidor está pronto')).toBeVisible()
  await press(page, 'Criar meu primeiro bot')

  await expect(heading(page, 'Crie o seu primeiro bot')).toBeVisible()
  const name = page.getByRole('textbox', { name: 'Nome' })
  const make = page.getByRole('button', { name: 'Criar bot' })
  // Nothing is filled in nor chosen for the person.
  await expect(name).toHaveValue('')
  await expect(page.getByRole('textbox', { name: 'O que deve fazer' })).toHaveValue('')
  await expect(page.locator('input[type="radio"]:checked')).toHaveCount(0)
  await expect(make).toBeDisabled()
  await name.fill('Bia Maria')
  await page.getByRole('radio', { name: 'Folha' }).check()
  await expect(make).toBeDisabled()
  await page.getByRole('radio', { name: 'Azul' }).check()
  await make.click()
  await expect(page.getByRole('alert')).toHaveText('Use só letras, números, - e _, sem espaços.')
  await name.fill('Bia')
  await make.click()

  await expect(page.getByRole('textbox', { name: 'Peça, anote ou pergunte' })).toHaveValue('')
  await expect(page.getByRole('navigation', { name: 'Conversas' }).getByRole('link', { name: /Bia/ })).toBeVisible()
})

test('a ready one only fills the form, which the person confirms', async ({ page }) => {
  await toFirstBot(page)
  await press(page, 'Ver modelos')
  await press(page, 'Usar Nina')
  await expect(page.getByRole('textbox', { name: 'Nome' })).toHaveValue('Nina')
  await expect(page.getByRole('textbox', { name: 'O que deve fazer' })).toHaveValue('Cuide da agenda e dos lembretes da pessoa.')
  await expect(page.getByRole('radio', { name: 'Arco' })).toBeChecked()
  await expect(page.getByRole('navigation', { name: 'Conversas' })).toHaveCount(0)
  await press(page, 'Criar bot')
  await expect(page.getByRole('navigation', { name: 'Conversas' }).getByRole('link', { name: /Nina/ })).toBeVisible()
})

test('going in without a bot ends the preparing', async ({ page }) => {
  await toFirstBot(page)
  await press(page, 'Voltar')
  await expect(heading(page, 'Seu servidor está pronto')).toBeVisible()
  await press(page, 'Entrar sem criar')
  // A home with no bot says so, and has no one to write to.
  await expect(page.getByText('Nenhum bot ainda').first()).toBeVisible()
  await expect(page.getByRole('textbox', { name: 'Peça, anote ou pergunte' })).toHaveCount(0)
  await expect(heading(page, 'Vamos preparar o seu servidor')).toHaveCount(0)
})

test('an API key connects the account too', async ({ page }) => {
  await page.goto('/?scene=first')
  await press(page, 'Continuar')
  await press(page, 'Pôr chave')
  const form = page.getByRole('dialog', { name: 'Chave de API' })
  await form.getByLabel('Chave do Claude Code').fill('sk-test-abcd')
  await page.keyboard.press('Enter')
  await expect(page.getByText('Chave de API com final abcd')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Continuar' })).toBeEnabled()
})

test('where only API keys are taken, no login is offered', async ({ page }) => {
  await page.goto('/?scene=keys')
  await press(page, 'Continuar')
  await expect(main(page)).toContainText('Falta a chave de API')
  await expect(page.getByRole('button', { name: 'Entrar no Claude' })).toHaveCount(0)

  await page.goto('/?scene=keys#/configuracoes/modelos')
  const accounts = page.getByRole('region', { name: 'Contas' })
  await expect(accounts).toContainText('Falta a chave de API')
  await expect(accounts.getByRole('button', { name: 'Conectar Claude Code' })).toHaveCount(0)
  await accounts.getByRole('button', { name: /^Claude Code/ }).click()
  const form = page.getByRole('dialog', { name: 'Conta' })
  await expect(form).not.toContainText('rode este comando')
  await form.getByLabel('Chave de API', { exact: true }).fill('sk-test-wxyz')
  await page.keyboard.press('Enter')
  await expect(accounts).toContainText('Chave de API com final wxyz')
})

/** Goes to it with the keyboard alone. */
async function tabTo(page: Page, target: Locator) {
  for (let tries = 0; tries < 30; tries += 1) {
    if (await target.evaluate((element) => element === document.activeElement).catch(() => false)) return
    await page.keyboard.press('Tab')
  }
  await expect(target).toBeFocused()
}

test('the whole of it is done with the keyboard alone', async ({ page }) => {
  await page.goto('/?scene=first')
  const enter = async (name: string) => {
    await tabTo(page, page.getByRole('button', { name, exact: true }))
    await page.keyboard.press('Enter')
  }
  await enter('Continuar')
  await enter('Entrar no Claude')
  await expect(page.getByRole('button', { name: 'Continuar' })).toBeEnabled()
  await enter('Continuar')
  await expect(heading(page, 'De onde você vai usar?')).toBeFocused()
  await enter('Continuar')
  await enter('Fazer depois')
  await enter('Terminar')
  await enter('Criar meu primeiro bot')

  await expect(page.getByRole('textbox', { name: 'Nome' })).toBeFocused()
  await page.keyboard.type('Bia')
  await tabTo(page, page.getByRole('radio', { name: 'Pétalas' }))
  await page.keyboard.press('Space')
  // The colours are one group more: the arrows go along it.
  await page.keyboard.press('Tab')
  const orange = page.getByRole('radio', { name: 'Laranja' })
  for (let tries = 0; tries < 8 && !(await orange.isChecked()); tries += 1) await page.keyboard.press('ArrowRight')
  await expect(orange).toBeChecked()
  await enter('Criar bot')
  await expect(page.getByRole('navigation', { name: 'Conversas' }).getByRole('link', { name: /Bia/ })).toBeVisible()
})

test('a phone prepares the server too', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await toFirstBot(page)
  await page.getByRole('textbox', { name: 'Nome' }).fill('Bia')
  await press(page, 'Escolher o rosto')
  const face = page.getByRole('dialog', { name: 'Rosto' })
  await face.getByRole('radio', { name: 'Trevo' }).check()
  await face.getByRole('radio', { name: 'Verde' }).check()
  await face.getByRole('button', { name: 'Pronto' }).click()
  await press(page, 'Criar bot')
  // A phone lands on the home, which lists what the bot can do.
  await expect(page.getByRole('link', { name: /Bia/ }).first()).toBeVisible()
})

test('the last step of the preparing tells of the usage map, and turns it off there', async ({ page }) => {
  await page.goto('/?scene=first')
  await toStep(page, 5)
  await expect(main(page)).toContainText('Avisa uma vez por dia que este servidor existe, sem dizer de quem é')
  const map = page.getByRole('switch', { name: 'Aparecer no mapa de uso' })
  await expect(map).toBeChecked()

  await map.focus()
  await page.keyboard.press('Space')

  await expect(map).not.toBeChecked()
})
