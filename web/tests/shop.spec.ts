/** The store over the demo: looking, finding, linking, saying who uses it and unlinking. */

import AxeBuilder from '@axe-core/playwright'
import { expect, test, type Page } from '@playwright/test'
import { atDrawingHour } from './drawingDay'
import { photographed } from './photos'
import { problemsOf } from './problems'
import { card, dialog, linkingDiscord, refusedByFigma, tile } from './regions'

const open = async (page: Page, path = '', scene = 'still') => {
  await atDrawingHour(page)
  await page.goto(`/?scene=${scene}#/prontos${path}`)
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
}

// Catches the outline of the sounds of the settings spreading to the filters of the store.
test('the filters of the services have no outline', async ({ page }) => {
  await open(page, '/servicos')
  const first = page.getByRole('main').getByRole('radiogroup').getByRole('radio').first()
  await expect(first).toHaveCSS('border-top-width', '0px')
})

const accessible = async (page: Page, only?: string) => {
  const scan = new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
  expect((await (only ? scan.include(only) : scan).analyze()).violations).toEqual([])
}
// The store behind a dialog, with all its cards, takes seconds to scan and is scanned by its own tests.
const dialogAccessible = (page: Page) => accessible(page, 'dialog[open]')

const search = (page: Page) => page.getByRole('searchbox', { name: 'Buscar na loja' })
// A linked one is read as linked before its name.

test('the front has the week, what is linked, what is from Brazil, services and bots', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '', 'store')
  await expect(card(page, 'Destaque da semana').getByRole('heading', { level: 2 })).toBeVisible()
  const main = page.getByRole('main')
  for (const name of ['Conectados', 'Do Brasil', 'Serviços', 'Bots']) await expect(main.getByRole('heading', { level: 2, name, exact: true })).toBeVisible()
  await expect(tile(page, 'Mercado Pago')).toContainText('Conectado')
  await expect(tile(page, 'Todoist')).toContainText('Entrar')
  await accessible(page)
  expect(problems).toEqual([])
})

// Apart from the front: to scan every card of the store takes seconds, and twice in one test took most of its time.
test('the front leads to the whole list of services', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '', 'store')
  await page.getByRole('main').getByRole('link', { name: 'Ver tudo: Serviços' }).click()
  await expect(page).toHaveURL(/#\/prontos\/servicos$/)
  await expect(page.getByRole('radio', { name: 'Todos' })).toBeChecked()
  await accessible(page)
  expect(problems).toEqual([])
})

test('one search finds services and ready things, and says when there is nothing', async ({ page }) => {
  await open(page)
  await search(page).fill('pix')
  await expect(tile(page, 'AbacatePay')).toBeVisible()
  await expect(page.getByRole('status').filter({ hasText: /resultado/ })).toBeAttached()
  await search(page).fill('nada disto aqui')
  await expect(page.getByText('Nada com esse nome.')).toBeVisible()
})

for (const width of [1440, 390])
  test(`the whole list is as tall before it is drawn as it is after, at ${width}`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 })
    await open(page, '/servicos')
    const heading = page.getByRole('main').getByRole('heading', { level: 2, name: 'Tarefas e notas' })
    const [told, drawn] = await heading.evaluate((title) => {
      const all = title.closest('section')?.parentElement
      if (!all) throw new Error('the list was not found')
      const told = all.offsetHeight
      for (const section of all.querySelectorAll('section')) section.style.contentVisibility = 'visible'
      return [told, all.offsetHeight]
    })
    expect(Math.abs(drawn - told)).toBeLessThanOrEqual(2)
  })

test('a service is linked, given to a bot and unlinked, from the keyboard', async ({ page }) => {
  // One walk of many steps over all the cards: more than half of the time of a test on a good machine.
  test.slow()
  const problems = problemsOf(page)
  await open(page, '/servicos', 'still&back=now')
  await tile(page, 'Notion').press('Enter')
  const notion = dialog(page, 'Notion')
  await expect(notion).toContainText('Oficial, do próprio Notion')
  await expect(notion.getByRole('radio', { name: 'Só minha' })).toBeChecked()
  await dialogAccessible(page)

  const opened = page.waitForEvent('popup')
  await notion.getByRole('button', { name: 'Conectar', exact: true }).click()
  await (await opened).close()
  await expect(notion).toContainText('Conectado, apenas sua')

  await notion.getByRole('combobox', { name: 'O que Nina pode fazer' }).selectOption({ label: 'Só lê' })
  await notion.getByRole('button', { name: 'Salvar' }).click()
  await expect(notion).toHaveCount(0)
  await tile(page, 'Notion').click()
  await expect(notion.getByRole('combobox', { name: 'O que Nina pode fazer' })).toHaveValue('reads')
  await dialogAccessible(page)
  await notion.getByRole('button', { name: 'Desconectar' }).click()
  await expect(tile(page, 'Notion')).not.toContainText('Conectado')
  expect(problems).toEqual([])
})

test('a request opens a conversation with the words typed and not sent', async ({ page }) => {
  await open(page, '/servicos', 'store')
  await tile(page, 'Notion').click()
  await dialog(page, 'Notion').getByRole('button', { name: 'Encontre a receita que salvei no Notion' }).click()
  await expect(dialog(page, 'Nova conversa').getByRole('textbox', { name: 'O que você precisa' })).toHaveValue('Encontre a receita que salvei no Notion')
})

test('an entry that ended says so and is entered again', async ({ page }) => {
  await open(page, '/servicos', 'store')
  await tile(page, 'Todoist').click()
  const todoist = dialog(page, 'Todoist')
  await expect(todoist).toContainText('Precisa entrar novamente')
  await expect(todoist).toContainText('O Todoist encerrou o seu acesso.')
  await dialogAccessible(page)
  await todoist.getByRole('button', { name: 'Entrar novamente' }).click()
  await expect(todoist).toContainText('Conclua o acesso ao Todoist')
})

test('a service that only takes programs it knows says so and can be added by hand', async ({ page }) => {
  await open(page, '/servicos')
  const figma = await refusedByFigma(page)
  await figma.getByRole('button', { name: 'Adicionar o seu' }).click()
  await expect(dialog(page, 'Adicionar o seu').getByRole('textbox', { name: 'Endereço' })).toHaveValue(/figma/)
})

// Catches a button that leads nowhere, or the registration asked of who cannot make it, the advanced mode included.
for (const [name, scene] of [['Google', 'store'], ['GitHub', 'store'], ['Slack', 'store'], ['Google', 'still'], ['Slack', 'still']] as const)
  test(`${name}, which nobody registered, only says it comes soon (${scene})`, async ({ page }) => {
    const problems = problemsOf(page)
    await open(page, '/servicos', scene)
    await tile(page, name).click()
    const service = dialog(page, name)
    await expect(service).toContainText('Disponível em breve')
    await expect(service).not.toContainText('Falta o cadastro')
    for (const label of ['Salvar', 'Conectar']) await expect(service.getByRole('button', { name: label, exact: true })).toHaveCount(0)
    await expect(service.getByRole('textbox')).toHaveCount(0)
    await expect(service.getByRole('listitem')).toHaveCount(0)
    await dialogAccessible(page)
    expect(problems).toEqual([])
  })

test('a service our registration opens has its button to connect', async ({ page }) => {
  await open(page, '/servicos', 'store&entry')
  await tile(page, 'GitHub').click()
  const github = dialog(page, 'GitHub')
  await expect(github.getByRole('button', { name: 'Conectar', exact: true })).toBeVisible()
  await expect(github).not.toContainText('Disponível em breve')
})

// Catches a house that registered its own and lost it: it keeps linking, and may still erase it.
test('a registration the house made keeps linking, and is forgotten after asking', async ({ page }) => {
  // One walk of many steps over all the cards: more than half of the time of a test on a good machine.
  test.slow()
  const problems = problemsOf(page)
  await open(page, '/servicos', 'registered')
  await tile(page, 'Google').click()
  const google = dialog(page, 'Google')
  await expect(google).toContainText('Cadastro feito: exemplo.apps.googleusercontent.com')
  await google.getByRole('button', { name: /^Google Docs/ }).click()
  const docs = dialog(page, 'Google Docs')
  const opened = page.waitForEvent('popup')
  await docs.getByRole('button', { name: 'Conectar', exact: true }).click()
  await (await opened).close()
  await expect(docs).toContainText('Conclua o acesso ao Google Docs')
  await docs.getByRole('button', { name: 'Voltar' }).click()
  await google.getByRole('button', { name: 'Apagar o cadastro' }).click()
  await dialog(page, 'Apagar o cadastro?').getByRole('button', { name: 'Apagar o cadastro' }).click()
  await expect(google).toContainText('Disponível em breve')
  await expect(google.getByRole('textbox')).toHaveCount(0)
  expect(problems).toEqual([])
})

test('a password vault is registered for some bots, and forgotten after asking', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '/servicos', 'store')
  await tile(page, '1Password').click()
  const vault = dialog(page, '1Password')
  await expect(vault).toContainText('Falta o cadastro')
  await vault.getByLabel('Token de acesso').fill('ops_exemplo')
  await vault.getByRole('switch', { name: /^Nina/ }).check()
  await vault.getByRole('button', { name: 'Salvar' }).click()
  await expect(vault).toContainText('3 itens no cofre')
  await expect(vault.getByRole('switch', { name: /^Nina/ })).toBeChecked()
  await dialogAccessible(page)

  await vault.getByRole('button', { name: 'Apagar o cadastro' }).click()
  await dialog(page, 'Apagar o cadastro?').getByRole('button', { name: 'Apagar o cadastro' }).click()
  await expect(vault).toContainText('Falta o cadastro')
  expect(problems).toEqual([])
})

// Catches a screen that still asks for a code typed in the chat, or that a keyboard cannot link.
test('the bot of Discord is registered and its chat linked by tapping the number it sent', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '/servicos', 'store')
  const discord = await linkingDiscord(page)
  await expect(discord.getByRole('link', { name: 'Abrir o Discord' })).toHaveAttribute('href', 'https://discord.com/users/500')
  // The numbers are said to who reads the screen, with what to do with them.
  await expect(discord.getByRole('status').filter({ hasText: 'Toque no número que o bot enviou' })).toContainText('47')
  await expect(discord).not.toContainText('código')
  await expect(discord.locator('img').first()).toHaveAttribute('src', /discord/)
  await dialogAccessible(page)
  // Nothing is left to submit, so there is one way out besides the cross.
  await expect(discord.getByRole('button', { name: 'Cancelar' })).toHaveCount(0)
  await discord.getByRole('button', { name: '47', exact: true }).press('Enter')
  await expect(discord.getByText('Conversa com @anarchy')).toBeFocused()
  await expect(discord.getByRole('button', { name: '47', exact: true })).toHaveCount(0)
  expect(problems).toEqual([])
})

// Catches a wrong number that ties, or that leaves the person with nothing to do next.
test('a wrong number is said, and the window waits for another', async ({ page }) => {
  await open(page, '/servicos', 'store')
  const discord = await linkingDiscord(page)
  await discord.getByRole('button', { name: '23', exact: true }).click()
  await expect(discord.getByRole('alert')).toContainText('O número não corresponde')
  // The focus was on a number that is gone: it goes to what says why.
  await expect(discord.locator('[tabindex="-1"]', { has: page.getByRole('alert') })).toBeFocused()
  await expect(discord).toContainText('Envie uma mensagem a @anarchy')
  await expect(discord).not.toContainText('Conversa com @anarchy')
})

// Catches a wait that ends and leaves the keyboard nowhere, with no way to begin another.
test('a wait that is over is said, and the keyboard is on what begins another', async ({ page }) => {
  await open(page, '/servicos', 'store')
  const discord = await linkingDiscord(page)
  await discord.getByRole('button', { name: '81', exact: true }).press('Enter')
  await expect(discord.getByRole('alert')).toContainText('O vínculo foi cancelado')
  const again = discord.getByRole('button', { name: 'Tentar novamente' })
  await expect(again).toBeFocused()
  await again.press('Enter')
  await expect(discord.getByRole('status').filter({ hasText: 'Toque no número' })).toBeFocused()
})

test('a middleman comes last and says what passes through it', async ({ page }) => {
  await open(page, '/servicos')
  const headings = page.getByRole('main').getByRole('heading', { level: 2 })
  await expect(headings.first()).toBeVisible()
  const titles = await headings.allTextContents()
  // After every subject, and before only what the person added by hand.
  expect(titles.indexOf('Por um intermediário')).toBeGreaterThan(titles.indexOf('Trabalho'))
  expect(titles.indexOf('Por um intermediário')).toBeGreaterThan(titles.indexOf('Site e programas'))
  await tile(page, 'Composio').click()
  await expect(dialog(page, 'Composio')).toContainText('passa pelos servidores do Composio')
})

test('who only reads sees the store without touching it', async ({ page }) => {
  await open(page, '', 'viewer')
  await expect(page.getByRole('button', { name: /^Adicionar / })).toHaveCount(0)
  await tile(page, 'Notion').click()
  await expect(dialog(page, 'Notion').getByRole('button', { name: 'Conectar', exact: true })).toHaveCount(0)
})

test('on a phone the store and a service are read whole', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await open(page, '', 'store')
  await accessible(page)
  await tile(page, 'Notion').click()
  await expect(dialog(page, 'Notion')).toContainText('Quem pode usar')
  await accessible(page)
})

photographed('Obsidian, of this computer', 'shop-obsidian', async (page) => {
  await open(page, '/servicos')
  await tile(page, 'Obsidian').click()
  await expect(dialog(page, 'Obsidian').getByRole('button', { name: 'Conectar', exact: true })).toBeVisible()
})

/** The form of a program of this computer, open over the store. */
async function addProgram(page: Page) {
  await open(page, '/servicos')
  await page.getByRole('main').getByRole('button', { name: 'Adicionar o seu' }).click()
  const adding = dialog(page, 'Adicionar o seu')
  await adding.getByRole('radio', { name: 'Programa' }).check()
  return { adding, command: adding.getByRole('textbox', { name: 'Comando' }), yes: adding.getByRole('checkbox', { name: /É executado como você/ }) }
}

photographed('a program of this computer, with its yes', 'shop-program', async (page) => {
  const { command, yes } = await addProgram(page)
  await command.fill('minha-agenda --so-ler')
  await yes.check()
  // Three kinds are as wide as the dialog of a phone, and nothing of it goes out sideways.
  const sideways = await dialog(page, 'Adicionar o seu').evaluate((box) => [box, ...box.querySelectorAll('*')].filter((one) => one.scrollWidth > one.clientWidth + 1 && getComputedStyle(one).overflowX === 'auto').length)
  expect(sideways).toBe(0)
})

for (const [name, shot, told] of [
  ['Notion', 'shop-moved', 'O endereço mudou. Entre novamente para usar o novo.'],
  ['Canva', 'shop-down', 'Fora do ar na lista da loja'],
] as const)
  photographed(`${name} as a list of the releases says it`, shot, async (page) => {
    await open(page, '/servicos', 'listed')
    await tile(page, name).click()
    await expect(dialog(page, name)).toContainText(told)
  })

test('what runs as the person is added only after their yes to the command shown', async ({ page }) => {
  const { adding, command, yes } = await addProgram(page)
  await adding.getByRole('textbox', { name: 'Nome' }).fill('Minha agenda')
  await command.fill('minha-agenda')
  await expect(adding.getByRole('button', { name: 'Salvar' })).toHaveCount(0)
  await yes.check()
  await command.fill('minha-agenda --tudo')
  await expect(yes).not.toBeChecked()
  await yes.check()
  await adding.getByRole('button', { name: 'Salvar' }).click()
  await expect(adding).toHaveCount(0)
  await expect(page.getByRole('main')).toContainText('Minha agenda')
})
