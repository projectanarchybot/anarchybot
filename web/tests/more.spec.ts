import { expect, test, type Page } from '@playwright/test'
import { openConversation } from './imitated'
import { faultless, problemsOf } from './problems'
import { composer, sayRefused } from './steer'
import { chooseIn, messageOf } from './talk'

test.use({ permissions: ['clipboard-read', 'clipboard-write'] })

const phone = { width: 390, height: 844 }
/** An afternoon, so that tonight is still to come. */
const NOW = new Date('2026-12-22T15:00:00-03:00')

async function open(page: Page, conversation: string) {
  await page.clock.setFixedTime(NOW)
  await page.goto(`/?scene=more#/conversa/${conversation}`)
  await expect(page.locator('article').first()).toBeVisible()
}

const press = (page: Page, name: string | RegExp) => page.getByRole('button', { name, exact: typeof name === 'string' }).click()
const queue = (page: Page) => page.getByRole('region', { name: 'Depois disto' })
const lines = (page: Page) => queue(page).getByRole('listitem')
const sendButton = (page: Page) => page.getByRole('button', { name: 'Enviar', exact: true })
const menuOf = (page: Page) => page.locator('[popover]:popover-open')

/** Writes something and asks for the menu of the button that sends, by the keyboard. */
async function later(page: Page, text: string) {
  // Holding the button is listened for once what was kept before is on screen.
  await expect(page.getByText('Amanhã, 8:00')).toBeVisible()
  await composer(page).fill(text)
  await sendButton(page).focus()
  await page.keyboard.press('ArrowUp')
  await expect(menuOf(page)).toBeVisible()
}

test('what waits is moved, changed and taken out, by the buttons and by dragging', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, 'pedidos')
  await expect(lines(page)).toContainText(['Ver o preço da van', 'Mandar a lista para a Bia', 'Marcar o dentista'])

  await press(page, 'Descer: Ver o preço da van')
  await expect(lines(page)).toContainText(['Mandar a lista para a Bia', 'Ver o preço da van', 'Marcar o dentista'])
  // The focus goes with the line.
  await expect(page.getByRole('button', { name: 'Descer: Ver o preço da van' })).toBeFocused()

  await lines(page).nth(2).dragTo(lines(page).nth(0))
  await expect(lines(page)).toContainText(['Marcar o dentista', 'Mandar a lista para a Bia', 'Ver o preço da van'])

  await press(page, 'Mudar: Marcar o dentista')
  const dialog = page.getByRole('dialog', { name: 'Mudar a solicitação' })
  await dialog.getByRole('textbox', { name: 'Solicitação' }).fill('Marcar o dentista de sexta')
  await dialog.getByRole('button', { name: 'Salvar' }).click()
  await expect(lines(page).first()).toContainText('Marcar o dentista de sexta')
  await expect(page.locator('article', { hasText: 'Marcar o dentista de sexta' })).toHaveCount(1)

  await press(page, 'Remover: Ver o preço da van')
  await expect(lines(page)).toHaveCount(2)
  await expect(page.locator('article', { hasText: 'Ver o preço da van' })).toHaveCount(0)
  await faultless(page, problems)
})

test('holding the button that sends keeps the message for later, and sends nothing', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, 'pedidos')
  await expect(page.getByText('Amanhã, 8:00')).toBeVisible()
  const written = await page.locator('article').count()
  await composer(page).fill('lembra o Tobias da conta')
  await sendButton(page).hover()
  await page.mouse.down()
  await expect(menuOf(page).getByRole('button', { name: /Hoje à noite/ })).toBeVisible()
  await page.mouse.up()
  await menuOf(page).getByRole('button', { name: /Amanhã cedo/ }).click()
  await expect(page.getByText('Amanhã, 8:00')).toHaveCount(2)
  await expect(composer(page)).toHaveValue('')
  await expect(page.locator('article')).toHaveCount(written)

  await press(page, 'Cancelar: lembra o Tobias da conta')
  await expect(page.getByText('Amanhã, 8:00')).toHaveCount(1)
  await faultless(page, problems)
})

test('the hour is chosen by the keyboard, and what is kept is changed until it goes', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, 'pedidos')
  await later(page, 'ligar para a oficina')
  await page.keyboard.press('Escape')
  await expect(menuOf(page)).toHaveCount(0)
  await expect(sendButton(page)).toBeFocused()

  await later(page, 'ligar para a oficina')
  await menuOf(page).getByRole('button', { name: 'Escolher dia e hora' }).click()
  const dialog = page.getByRole('dialog', { name: 'Agendar' })
  await dialog.getByLabel('Hora').fill('09:00')
  await dialog.getByRole('button', { name: 'Agendar' }).click()
  await expect(dialog.getByRole('alert')).toHaveText('Escolha um horário futuro.')
  await dialog.getByLabel('Hora').fill('17:00')
  await dialog.getByRole('button', { name: 'Agendar' }).click()
  await expect(page.getByText('Hoje, 17:00')).toBeVisible()

  await press(page, 'Mudar: Hoje, 17:00, ligar para a oficina')
  const changing = page.getByRole('dialog', { name: 'Mudar o agendado' })
  await changing.getByRole('textbox', { name: 'Mensagem' }).fill('ligar para o Carlos')
  await changing.getByRole('button', { name: 'Salvar' }).click()
  await expect(page.getByRole('button', { name: 'Cancelar: ligar para o Carlos' })).toBeVisible()
  await faultless(page, problems)
})

test('a proposal is taken by one press, or answered in words', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, 'viagem')
  await press(page, 'Outra ideia')
  await expect(composer(page)).toBeFocused()
  await press(page, 'Prosseguir')
  await expect(page.locator('article', { hasText: 'Prosseguir' })).toHaveCount(1)
  await expect(page.getByRole('button', { name: 'Outra ideia' })).toHaveCount(0)
  await faultless(page, problems)
})

test('next steps are ticked and go in one message', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, 'contas')
  await page.getByRole('checkbox', { name: 'Avisar quem ainda deve' }).check()
  await page.getByRole('checkbox', { name: 'Separar as contas de janeiro' }).check()
  await press(page, 'Fazer os 2')
  await expect(page.locator('article', { hasText: '- Avisar quem ainda deve' })).toHaveCount(1)
  await expect(page.getByRole('checkbox')).toHaveCount(0)
  await expect(page.getByRole('list', { name: 'Próximos passos' })).toContainText('Baixar os recibos')
  await faultless(page, problems)
})

test('a text ready to be sent is copied, changed and taken to the mail', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, 'revisao')
  const card = page.getByRole('region', { name: 'Para a oficina' })
  await card.getByRole('button', { name: 'Mudar' }).click()
  const dialog = page.getByRole('dialog', { name: 'Mudar o texto' })
  await dialog.getByRole('textbox', { name: 'Texto' }).fill('Sexta, às 9:00?')
  await dialog.getByRole('button', { name: 'Salvar' }).click()
  await card.getByRole('button', { name: 'Copiar' }).click()
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('Sexta, às 9:00?')
  // What was changed is still there when the page is loaded again.
  await page.reload()
  await expect(card).toContainText('Sexta, às 9:00?')
  await faultless(page, problems)
  await card.getByRole('button', { name: 'Enviar por e-mail' }).click()
  await expect(page).toHaveURL(/#\/email\//)
})

test('a pause of more than an hour says the hour again', async ({ page }) => {
  await open(page, 'encomenda')
  await expect(page.getByText('Hoje, 14:32')).toBeVisible()
  // What was said a minute after its question has no line of its own.
  await expect(page.getByText('Hoje, 14:33')).toHaveCount(0)
})

test('an answer goes on to a group, saying whose it is and where from', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, 'revisao')
  await chooseIn(page, messageOf(page, 'r2'), 'Enviar para um grupo')
  const dialog = page.getByRole('dialog', { name: 'Enviar para um grupo' })
  await dialog.getByRole('searchbox', { name: 'Buscar grupo' }).fill('cas')
  await expect(dialog.getByRole('checkbox')).toHaveCount(1)
  await dialog.getByRole('checkbox', { name: /Casa/ }).check()
  await faultless(page, problems)
  await dialog.getByRole('button', { name: 'Enviar' }).click()
  await expect(dialog).toHaveCount(0)
  await page.evaluate(() => (location.hash = '#/conversa/casa'))
  await expect(page.getByText('De Tobias, em Revisão do carro')).toBeVisible()
})

test('a message is kept among the favourites and taken out again', async ({ page }) => {
  await open(page, 'viagem')
  await chooseIn(page, messageOf(page, 'v2'), 'Favoritar')
  await chooseIn(page, messageOf(page, 'v2'), 'Remover das favoritas')
  await messageOf(page, 'v2').hover()
  await messageOf(page, 'v2').getByRole('button', { name: 'Opções da mensagem' }).click()
  await expect(page.getByRole('button', { name: 'Favoritar', exact: true })).toBeVisible()
})

test('the search is narrowed by one touch each, and the address keeps it', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, 'viagem')
  await page.keyboard.press('Control+k')
  const search = page.getByRole('dialog', { name: 'Buscar' })
  const found = search.getByRole('option')
  await search.getByRole('button', { name: 'Favoritas' }).click()
  await expect(found).toHaveCount(1)
  await expect(found).toContainText(['Revisão do carro'])
  await expect(page).toHaveURL(/\?busca=favourites=true$/)

  await page.reload()
  await expect(search.getByRole('button', { name: 'Favoritas' })).toHaveAttribute('aria-pressed', 'true')
  await search.getByRole('button', { name: 'Favoritas' }).click()

  await search.getByRole('button', { name: 'Quem' }).click()
  await menuOf(page).getByRole('button', { name: 'Rui' }).click()
  await expect(found).toContainText(['Viagem para Recife'])
  await expect(found).toHaveCount(1)
  await search.getByRole('button', { name: 'Tipo' }).click()
  await menuOf(page).getByRole('button', { name: 'Link' }).click()
  await expect(search.getByText('Nada encontrado')).toBeVisible()
  await faultless(page, problems)

  await page.keyboard.press('Escape')
  await expect(search).toHaveCount(0)
  await expect(page).toHaveURL(/#\/conversa\/viagem$/)
})

/** One picture of each piece of the drawing, by its number. */
const PICTURES: { name: string; conversation: string; prepare: (page: Page) => Promise<unknown> }[] = [
  { name: 'f364', conversation: 'pedidos', prepare: (page) => expect(queue(page)).toBeVisible() },
  {
    name: 'f365',
    conversation: 'viagem',
    prepare: async (page) => {
      await page.keyboard.press('Control+k')
      await page.getByRole('button', { name: 'Favoritas' }).click()
      await expect(page.getByRole('option')).toHaveCount(1)
    },
  },
  {
    name: 'f366',
    conversation: 'viagem',
    prepare: async (page) => {
      await chooseIn(page, messageOf(page, 'v2'), 'Favoritar')
      await messageOf(page, 'v2').hover()
      await messageOf(page, 'v2').getByRole('button', { name: 'Opções da mensagem' }).click()
      await expect(page.getByRole('button', { name: 'Remover das favoritas' })).toBeVisible()
    },
  },
  { name: 'f368', conversation: 'encomenda', prepare: (page) => expect(page.getByText('Hoje, 14:32')).toBeVisible() },
  { name: 'f371', conversation: 'viagem', prepare: (page) => expect(page.getByRole('button', { name: 'Prosseguir' })).toBeVisible() },
  { name: 'f426', conversation: 'pedidos', prepare: (page) => later(page, 'lembra a Bia de levar o exame') },
  { name: 'f426-agendada', conversation: 'pedidos', prepare: (page) => expect(page.getByText('Amanhã, 8:00')).toBeVisible() },
  {
    name: 'f430',
    conversation: 'revisao',
    prepare: async (page) => {
      await chooseIn(page, messageOf(page, 'r2'), 'Enviar para um grupo')
      await page.getByRole('checkbox', { name: /Viagem/ }).check()
    },
  },
  {
    name: 'f436',
    conversation: 'contas',
    prepare: async (page) => {
      await page.getByRole('checkbox', { name: 'Avisar quem ainda deve' }).check()
      await page.getByRole('checkbox', { name: 'Separar as contas de janeiro' }).check()
    },
  },
  { name: 'f437', conversation: 'revisao', prepare: (page) => expect(page.getByRole('button', { name: 'Enviar por e-mail' })).toBeVisible() },
]

for (const [theme, scheme] of [['claro', 'light'], ['escuro', 'dark']] as const) {
  for (const [suffix, size] of [['', undefined], ['-390', phone]] as const) {
    for (const picture of PICTURES) {
      const name = `${picture.name}-${theme}${suffix}`
      test(name, async ({ page }) => {
        const problems = problemsOf(page)
        await page.emulateMedia({ colorScheme: scheme, reducedMotion: 'reduce' })
        if (size) await page.setViewportSize(size)
        await open(page, picture.conversation)
        await picture.prepare(page)
        await page.evaluate(() => document.fonts.ready)
        await expect(page.locator('#opening')).toHaveCount(0)
        await page.screenshot({ path: `shots/${name}.png` })
        await faultless(page, problems)
      })
    }

    const unsent = `f434-nao-enviada-${theme}${suffix}`
    test(unsent, async ({ page }) => {
      await page.emulateMedia({ colorScheme: scheme, reducedMotion: 'reduce' })
      const server = await openConversation(page)
      await sayRefused(server, page, 'Veja o carrinho')
      // A phone shows one screen at a time: the conversation by its address, not the list.
      if (size) {
        await page.setViewportSize(size)
        await page.goto('/#/conversa/c1')
      }
      await expect(page.getByRole('button', { name: 'Tentar novamente' })).toBeVisible()
      await page.evaluate(() => document.fonts.ready)
      await expect(page.locator('#opening')).toHaveCount(0)
      await page.screenshot({ path: `shots/${unsent}.png` })
    })
  }
}
