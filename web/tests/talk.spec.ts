import { expect, test, type Page } from '@playwright/test'
import { botList, drag, itemOf, lineOf, openMore } from './arranged'
import { problemsOf } from './problems'
import { composer } from './steer'
import { chooseIn, messageOf } from './talk'

const phone = { width: 390, height: 844 }

async function open(page: Page, conversation: string) {
  await page.goto(`/?scene=talk#/conversa/${conversation}`)
  await expect(page.locator('article').first()).toBeVisible()
}

/** A picture of the demonstration has no file behind it. */
const problemsBesidesPictures = (page: Page) => {
  const problems = problemsOf(page)
  return () => problems.filter((one) => !one.includes('Failed to load resource'))
}

test('a yes to a plain question is sent, and the same sign again takes it back', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, 'dentista')
  const asked = messageOf(page, 'd1')

  await chooseIn(page, asked, 'Reagir com 👍')
  await expect(page.locator('article').filter({ hasText: 'sim' })).toBeVisible()
  await expect(asked.getByRole('listitem').filter({ hasText: '👍' })).toBeVisible()

  await chooseIn(page, asked, 'Reagir com 👍')
  await expect(asked.getByRole('listitem').filter({ hasText: '👍' })).toHaveCount(0)
  expect(problems).toEqual([])
})

test('two pieces are quoted, one is taken out, and the other goes with what is sent', async ({ page }) => {
  const problems = problemsBesidesPictures(page)
  await open(page, 'viagem')
  const said = messageOf(page, 'v2')

  await chooseIn(page, said, 'Responder a esta')
  await chooseIn(page, said, 'Citar um trecho')
  await page.getByRole('dialog', { name: 'Escolha o trecho' }).getByRole('button', { name: 'O Hotel da Aurora é o mais barato.' }).click()
  const drop = page.getByRole('button', { name: 'Remover o trecho' })
  await expect(drop).toHaveCount(2)
  await drop.first().click()
  await expect(drop).toHaveCount(1)

  await composer(page).fill('Quanto dá a diferença com café?')
  await composer(page).press('Enter')
  const sent = page.locator('article').filter({ hasText: 'Quanto dá a diferença com café?' })
  await expect(sent).toContainText('O Hotel da Aurora é o mais barato.')
  await expect(drop).toHaveCount(0)
  expect(problems()).toEqual([])
})

test('the suggestion is written and not sent', async ({ page }) => {
  await open(page, 'viagem')
  const messages = await page.locator('article').count()
  await page.getByRole('button', { name: 'Usar a sugestão: Reserve o mais barato' }).click()
  await expect(composer(page)).toHaveValue('Reserve o mais barato')
  await expect(page.getByRole('button', { name: /^Usar a sugestão/ })).toHaveCount(0)
  await expect(page.locator('article')).toHaveCount(messages)
})

test('a piece goes to a side subject and what it found comes back', async ({ page }) => {
  await open(page, 'viagem')
  await expect(page.getByText('Voltou de Passeios em Olinda')).toBeVisible()

  await chooseIn(page, messageOf(page, 'v2'), 'Levar para outra conversa')
  await expect(page.getByRole('heading', { level: 1 })).toContainText('A Pousada do Porto')
  await chooseIn(page, page.locator('article').first(), 'Voltar com isto')
  await expect(page).toHaveURL(/#\/conversa\/viagem$/)
  await expect(page.getByText(/^Voltou de A Pousada do Porto/)).toBeVisible()
})

test('a link has its card, and the switch turns cards off', async ({ page }) => {
  await open(page, 'viagem')
  const card = page.getByRole('link', { name: /Quartos a duas quadras da praia de Boa Viagem/ })
  await expect(card).toHaveAttribute('href', 'https://pousada.exemplo.com')

  await page.evaluate(() => (location.hash = '#/configuracoes/aparencia'))
  await page.getByRole('switch', { name: /Cartões de links/ }).uncheck()
  await page.evaluate(() => (location.hash = '#/conversa/viagem'))
  await expect(messageOf(page, 'v4')).toBeVisible()
  await expect(card).toHaveCount(0)
})

test('one press stops the bot and sends what was written', async ({ page }) => {
  await open(page, 'precos')
  await composer(page).fill('Só o hotel, sem passagem')
  await page.getByRole('button', { name: 'Parar e enviar este' }).click()
  await expect(composer(page)).toHaveValue('')
  await expect(page.locator('article').filter({ hasText: 'Só o hotel, sem passagem' })).toBeVisible()
})

test('a conversation is marked as not read, and opening it reads it', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=talk#/conversas')
  const bots = botList(page)

  await openMore(page, bots, 'Nina')
  await itemOf(page, 'Marcar como não lida').click()
  await expect(lineOf(bots, 'Nina')).toContainText('Não lida')

  await lineOf(bots, 'Nina').click()
  await expect(messageOf(page, 'd1')).toBeVisible()
  await expect(lineOf(bots, 'Nina')).not.toContainText('Não lida')
  expect(problems).toEqual([])
})

test('on a phone each line of a table is a card, and the whole table is one press away', async ({ page }) => {
  await page.setViewportSize(phone)
  await open(page, 'viagem')
  const table = messageOf(page, 'v3')
  await expect(table.getByRole('heading', { name: 'Hotel da Aurora' })).toBeVisible()
  await expect(table.getByText('Distância da praia').first()).toBeVisible()
  await table.getByRole('button', { name: 'Ver inteira' }).click()
  await expect(page.getByRole('dialog', { name: 'Tabela' }).getByRole('table')).toBeVisible()
})

test('the keyboard alone opens the menu of a message and gives a sign', async ({ page }) => {
  await open(page, 'dentista')
  const more = messageOf(page, 'd1').getByRole('button', { name: 'Opções da mensagem' })
  await more.focus()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('button', { name: 'Reagir com 👍' })).toBeVisible()
  await page.keyboard.press('Tab')
  await expect(page.getByRole('button', { name: 'Reagir com 👍' })).toBeFocused()
  await page.keyboard.press('Tab')
  await page.keyboard.press('Enter')
  await expect(messageOf(page, 'd1').getByRole('listitem').filter({ hasText: '🎉' })).toBeVisible()
})

test.describe('with a finger', () => {
  test.use({ hasTouch: true, isMobile: true, viewport: phone })

  test('a held message opens its menu', async ({ page }) => {
    await open(page, 'dentista')
    await expect(messageOf(page, 'd1').getByRole('button', { name: 'Opções da mensagem' })).toBeAttached()
    await messageOf(page, 'd1').getByRole('heading').dispatchEvent('pointerdown', { pointerType: 'touch' })
    await expect(page.getByRole('button', { name: 'Responder a esta' })).toBeVisible()
  })

  // What the menu answers, a finger answers by dragging it, and nothing else moves it.
  test('an answer dragged to the right is replied to, as by the menu', async ({ page }) => {
    const problems = problemsOf(page)
    await open(page, 'dentista')
    const answer = messageOf(page, 'd1')
    await drag(page, answer.getByRole('heading'), { x: 120, from: 40 })
    await expect(page.getByRole('button', { name: 'Remover o trecho' })).toHaveCount(1)
    await expect(composer(page)).not.toBeFocused()
    await expect(answer).toHaveCSS('transform', 'none')
    expect(problems).toEqual([])
  })

  test('a finger that scrolls, comes from the edge or is on what scrolls sideways replies to nothing', async ({ page }) => {
    await open(page, 'dentista')
    const answer = messageOf(page, 'd1')
    const heading = answer.getByRole('heading')
    await expect(answer).toHaveCSS('touch-action', 'pan-y pinch-zoom')
    await drag(page, heading, { y: -120 })
    // The system takes what starts at the edge of the screen to go back.
    await drag(page, answer, { x: 120, from: 2 })
    await answer.evaluate((row) => {
      const wide = document.createElement('div')
      wide.id = 'wide'
      wide.style.cssText = 'grid-column: 1 / -1; overflow-x: auto; white-space: nowrap'
      wide.textContent = 'R$ 180 '.repeat(40)
      row.append(wide)
    })
    await drag(page, page.locator('#wide'), { x: 120, from: 40 })
    await expect(page.getByRole('button', { name: 'Remover o trecho' })).toHaveCount(0)
  })
})

test('a PDF and its photos are seen in the message, and a photo that will not open keeps its place', async ({ page }) => {
  await open(page, 'viagem')
  const sent = messageOf(page, 'v1')
  await expect(sent.getByText('Contrato do aluguel', { exact: true })).toBeVisible()
  await expect(sent.getByText('PDF, 12 páginas')).toBeVisible()
  // The demonstration has no file behind a picture.
  await expect(sent.getByRole('link', { name: 'quarto.jpg' })).toBeVisible()
  await expect(sent.getByRole('img', { name: 'quarto.jpg' })).toHaveCount(0)
})

// In every line it would weigh on a long conversation.
test('the menu of a message is built only once it is asked for', async ({ page }) => {
  await open(page, 'dentista')
  const asked = messageOf(page, 'd1')
  await expect(asked.locator('[popover]')).toHaveCount(0)
  await asked.getByRole('button', { name: 'Opções da mensagem' }).click()
  await expect(page.getByRole('button', { name: 'Responder a esta' })).toBeVisible()
  await expect(asked.locator('[popover]')).toHaveCount(1)
})
