import { expect, test, type Locator, type Page } from '@playwright/test'
import { ACCOUNT, connectAccount, FIRST_BOT, heading, press, toFirstBot } from './preparing'

const main = (page: Page) => page.getByRole('main')

const serverName = (page: Page) => page.getByRole('textbox', { name: 'Nome do servidor' })
const goOn = (page: Page) => page.getByRole('button', { name: 'Continuar' })

test('a new server is asked for the account and then for its first bot, made from nothing', async ({ page }) => {
  await page.goto('/?scene=first')
  await expect(heading(page, ACCOUNT)).toBeVisible()
  await expect(main(page)).toContainText('Pergunta 1 de 2')
  await expect(main(page)).toContainText('Já conferi tudo em “marina-pc”')
  await expect(main(page)).toContainText('Linux, 66 GB livres, internet e navegador')
  await expect(main(page)).toContainText('Só neste computador, um backup por dia. Altere em Configurações')
  // Before a name is chosen, the card shows the one of the computer.
  await expect(main(page)).not.toContainText('O nome que você escolheu')
  await expect(serverName(page)).toHaveValue('')
  await expect(goOn(page)).toBeDisabled()
  await connectAccount(page)
  await press(page, 'Continuar')

  await expect(heading(page, FIRST_BOT)).toBeVisible()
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

test('whoever has an account already is asked only for the bot, and can go back to the question', async ({ page }) => {
  await page.goto('/?scene=first&has=account')
  await expect(heading(page, FIRST_BOT)).toBeVisible()
  await press(page, 'Voltar')
  await expect(heading(page, ACCOUNT)).toBeVisible()
  await expect(main(page)).toContainText('Conectado com a sua conta')
  // Going back stays: what was skipped once is not skipped again.
  await press(page, 'Continuar')
  await expect(heading(page, FIRST_BOT)).toBeVisible()
})

test('what the computer lacks is said on the first question, with the way to look again', async ({ page }) => {
  await page.goto('/?scene=first&has=account&computer=offline')
  await expect(heading(page, ACCOUNT)).toBeVisible()
  await expect(main(page)).toContainText('Sem conexão agora')
  await expect(main(page)).not.toContainText('Já conferi tudo')
  await press(page, 'Verificar novamente')
  await expect(main(page)).toContainText('Sem conexão agora')

  await page.goto('/?scene=first&computer=nobrowser')
  // The program brings one by itself: nothing asks the person to install it.
  await expect(main(page)).toContainText('Sem internet para baixar o navegador')
  await expect(main(page)).not.toContainText('Instale o Chrome')
  await main(page).getByRole('button', { name: 'Tentar novamente' }).click()
  await expect(main(page)).toContainText('Baixando o navegador: 45%')
})

test('with neither program of an account, the question says what is missing and does not go on', async ({ page }) => {
  await page.goto('/?scene=first&has=notool')
  await expect(page.getByRole('alert')).toHaveText('Para continuar, entre no Claude ou no ChatGPT.')
  await expect(goOn(page)).toBeDisabled()
  await expect(main(page)).not.toContainText('npm install')
  await expect(page.getByRole('button', { name: 'Entrar no Claude' })).toBeEnabled()
})

// From an empty computer to the first answer with nothing typed but what the person chooses.
test('one touch installs the program that is missing, signs in, and the first bot answers', async ({ page }) => {
  await page.goto('/?scene=first')
  await expect(main(page)).toContainText('Baixa o programa oficial da OpenAI, verifica e guarda nas pastas do anarchy. É possível parar.')
  await expect(main(page)).not.toContainText('npm install')
  await press(page, 'Entrar no ChatGPT')
  await expect(page.getByRole('progressbar', { name: 'Instalando o Codex' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Entrar no ChatGPT' })).toHaveCount(0)
  // No second touch: the sign-in follows the installation by itself.
  await expect(main(page)).toContainText('Conectado com a sua conta')
  await press(page, 'Continuar')
  await press(page, 'Ver modelos')
  await press(page, 'Usar Nina')
  await press(page, 'Criar bot')
  await expect(page.getByRole('navigation', { name: 'Conversas' }).getByRole('link', { name: /Nina/ })).toBeVisible()
})

test('one program is installed at a time, and stopping it signs nobody in', async ({ page }) => {
  await page.goto('/?scene=first&has=notool')
  await press(page, 'Entrar no Claude')
  await expect(page.getByRole('button', { name: 'Entrar no ChatGPT' })).toBeDisabled()
  await press(page, 'Parar')
  await expect(page.getByRole('button', { name: 'Entrar no Claude' })).toBeEnabled()
  await expect(page.getByRole('progressbar')).toHaveCount(0)
  await expect(main(page)).not.toContainText('Conectado com a sua conta')
})

test('a sign-in asked before the page was loaded again goes on once the program is there', async ({ page }) => {
  // As the tab is left when it is loaded again while the program was being installed.
  await page.addInitScript(() => sessionStorage.setItem('anarchy.enterOnceInstalled', 'claude'))
  await page.goto('/?scene=first')
  await expect(main(page)).toContainText('Conectado com a sua conta')
})

test('going in without a bot ends the preparing', async ({ page }) => {
  await toFirstBot(page)
  await press(page, 'Fazer depois')
  // A home with no bot says so, and has no one to write to.
  await expect(page.getByText('Nenhum bot ainda').first()).toBeVisible()
  await expect(page.getByRole('textbox', { name: 'Peça, anote ou pergunte' })).toHaveCount(0)
  await expect(heading(page, FIRST_BOT)).toHaveCount(0)
})

test('the server is called what the person writes, as plain text of up to 40 characters', async ({ page }) => {
  await page.goto('/?scene=first')
  const field = serverName(page)
  const write = async (name: string) => {
    await field.fill(name)
    await field.press('Enter')
  }
  await write('Casa da Bia 🏡')
  await expect(main(page)).toContainText('O nome que você escolheu')
  await expect(main(page)).toContainText('Já conferi tudo em “Casa da Bia 🏡”')
  await write('<b>Ivo</b>')
  await expect(main(page)).toContainText('Já conferi tudo em “<b>Ivo</b>”')
  await write('é'.repeat(45))
  await expect(field).toHaveValue('é'.repeat(40))
  await expect(main(page)).toContainText(`Já conferi tudo em “${'é'.repeat(40)}”`)
  await write('   ')
  await expect(main(page)).toContainText('Já conferi tudo em “marina-pc”')
  await expect(main(page)).not.toContainText('O nome que você escolheu')

  // Typed and left without Enter, it is kept before going on, and the settings change it.
  await field.fill('Casa')
  await connectAccount(page)
  await press(page, 'Continuar')
  await press(page, 'Fazer depois')
  await page.evaluate(() => (location.hash = '#/configuracoes/servidor'))
  const card = page.getByRole('region', { name: 'Este servidor' })
  await expect(card).toContainText('Casa')
  await card.getByRole('button', { name: 'Mudar nome do servidor' }).click()
  const asked = page.getByRole('dialog', { name: 'Mudar nome do servidor' })
  await expect(asked.getByRole('textbox', { name: 'Nome do servidor' })).toHaveValue('Casa')
  await asked.getByRole('textbox', { name: 'Nome do servidor' }).fill('')
  await asked.getByRole('button', { name: 'Salvar' }).click()
  await expect(asked).toHaveCount(0)
  await expect(card).toContainText('marina-pc')
})

test('a computer reached from another is called by the name of the server', async ({ page, baseURL }) => {
  const away = new URL(baseURL!)
  away.hostname = 'casa.localhost'
  await page.goto(`${away.origin}/?scene=first&called=Casa`)
  await expect(main(page)).toContainText('Só no computador “Casa”, um backup por dia')
  await expect(main(page)).not.toContainText('neste computador')
})

test('an API key connects the account too', async ({ page }) => {
  await page.goto('/?scene=first')
  await press(page, 'Informar chave')
  const form = page.getByRole('dialog', { name: 'Chave de API' })
  await form.getByLabel('Chave do Claude Code').fill('sk-test-abcd')
  await page.keyboard.press('Enter')
  await expect(page.getByText('Chave de API com final abcd')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Continuar' })).toBeEnabled()
})

test('where only API keys are taken, no login is offered', async ({ page }) => {
  await page.goto('/?scene=keys')
  await expect(main(page)).toContainText('Falta a chave de API')
  await expect(page.getByRole('button', { name: 'Entrar no Claude' })).toHaveCount(0)
  // The program that is not there is not to be installed by hand either: a key is what it lacks.
  await expect(main(page)).not.toContainText('npm install')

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
  await expect(heading(page, ACCOUNT)).toBeFocused()
  await enter('Entrar no Claude')
  await expect(page.getByRole('button', { name: 'Continuar' })).toBeEnabled()
  await enter('Continuar')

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

test('on a narrow phone, light or dark, the question fits and its button stays in reach', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 568 })
  for (const scheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme: scheme })
    await page.goto('/?scene=first')
    await expect(main(page)).toContainText('1 de 2')
    await expect(serverName(page)).toBeAttached()
    await expect(goOn(page)).toBeInViewport()
    expect(await main(page).evaluate((element) => element.scrollWidth - element.clientWidth)).toBe(0)
  }
})
