import { expect, test, type Page } from '@playwright/test'
import { openLive } from './liveScene'
import { addButton, openNewConversation } from './organize'

const composer = (page: Page) => page.getByRole('textbox', { name: 'Peça, anote ou pergunte' })
const distanceFromEnd = (page: Page) =>
  page.locator('[data-scroller]').evaluate((scroller) => scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight)

test('an answer arrives, ends and leaves no pill behind', async ({ page }) => {
  await openLive(page)
  await expect(page.getByText(/^Ivo (pensando$|escrevendo$|está (?!respondendo))/)).toBeVisible()
  await expect(page.getByText('Pode enviar.')).toBeVisible()
  await expect(page.getByText('Ivo terminou', { exact: true }).last()).toBeVisible()
  await expect(page.locator('.caret')).toHaveCount(0)
  await expect(page.getByText('Ivo terminou', { exact: true })).toHaveCount(0, { timeout: 6000 })
})

test('Enter sends, Shift+Enter breaks the line, and the called agents answer in turn', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  await composer(page).fill('@Nina, veja isto')
  await composer(page).press('Shift+Enter')
  await composer(page).pressSequentially('@Ivo, revise')
  await composer(page).press('Enter')

  await expect(composer(page)).toHaveValue('')
  await expect(page.getByText('@Nina, veja isto\n@Ivo, revise')).toBeVisible()
  await expect(page.getByText('Ivo na fila')).toBeVisible()
  await expect(page.locator('pre', { hasText: 'pedido.chave_unica()' })).toBeVisible()
  await expect(page.getByText('valor diferente gera outra chave')).toBeVisible({ timeout: 10_000 })
})

test('authorizing shows the result, records the step and clears the request', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  const card = page.getByRole('region', { name: 'Nina solicita: executar um comando' })
  await card.getByRole('button', { name: 'Autorizar' }).click()
  await expect(card.getByRole('button', { name: 'Enviando sua resposta' })).toBeVisible()
  await expect(card.getByRole('button', { name: 'Autorizado' })).toBeVisible()
  await expect(card).toHaveCount(0)
  await expect(page.locator('article').getByRole('listitem').filter({ hasText: 'git push origin corrige-pix' })).toBeVisible()
  await expect(page.getByRole('link', { name: 'Pix cobrado em dobro' }).getByText('espera você', { exact: true })).toHaveCount(0)
})

test('refusing marks the step as not done', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  await page.getByRole('button', { name: 'Recusar' }).click()
  const step = page.locator('article').getByRole('listitem').filter({ hasText: 'git push origin corrige-pix' })
  await expect(step.getByRole('img', { name: 'Recusado' })).toBeVisible()
})

test('stopping keeps what was written and offers to continue', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  await composer(page).fill('@Nina, explica')
  await composer(page).press('Enter')
  await expect(page.getByText('Vou olhar isso agora')).toBeVisible()
  await page.getByRole('button', { name: 'Parar Nina' }).click()
  await expect(page.getByText('Nina parou no meio').last()).toBeVisible()
  await expect(page.getByText('Vou olhar isso agora')).toBeVisible()
  await page.getByRole('button', { name: 'Continuar' }).click()
  await expect(page.getByText('Continuando de onde parei')).toBeVisible()
})

test('the drawer opens, shows the whole file, closes with Escape and gives the focus back', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  const open = page.getByRole('button', { name: 'Ver código' })
  await open.click()
  const drawer = page.getByRole('dialog', { name: 'Mudanças de Nina' })
  await drawer.getByRole('radio', { name: 'Arquivo inteiro' }).check()
  await expect(drawer.getByText('pub struct Cobranca {')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(drawer).toHaveCount(0)
  await expect(open).toBeFocused()

  await open.click()
  await drawer.getByRole('button', { name: 'Pedir ajuste' }).click()
  await expect(composer(page)).toHaveValue('@Nina ')
  await expect(composer(page)).toBeFocused()
})

test('stays at the end while text arrives, but not when the person is reading above', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 480 })
  await page.goto('/?scene=still#/conversas')
  await composer(page).fill('@Nina, explica')
  await composer(page).press('Enter')
  await expect(page.getByText('Depois rodo os testes')).toBeVisible()
  expect(await distanceFromEnd(page)).toBeLessThan(2)

  await composer(page).fill('@Nina, de novo')
  await composer(page).press('Enter')
  await expect(page.getByText(/^Nina (pensando|escrevendo)$/).last()).toBeVisible()
  await page.locator('[data-scroller]').hover()
  await page.mouse.wheel(0, -400)
  await expect.poll(() => distanceFromEnd(page)).toBeGreaterThan(200)
  const top = await page.locator('[data-scroller]').evaluate((scroller) => scroller.scrollTop)
  await page.waitForTimeout(600)
  expect(await page.locator('[data-scroller]').evaluate((scroller) => scroller.scrollTop)).toBe(top)
})

test('older messages come in above without moving what is being read', async ({ page }) => {
  await page.goto('/?scene=still#/conversa/agenda')
  const messages = page.locator('article')
  await expect(messages.first()).toBeAttached()
  // Goes close to the top, where older messages are asked for, and keeps an eye on the first one there.
  const before = await page.locator('[data-scroller]').evaluate((scroller) => {
    scroller.scrollTop = 300
    const first = scroller.querySelector('article')
    return { id: first?.id ?? '', top: first?.getBoundingClientRect().top ?? 0, count: scroller.querySelectorAll('article').length }
  })
  await expect.poll(() => messages.count()).toBeGreaterThan(before.count)
  const after = await page.locator('[data-scroller]').evaluate(async (_, id) => {
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
    return document.getElementById(id)?.getBoundingClientRect().top ?? 1e9
  }, before.id)
  expect(Math.abs(after - before.top)).toBeLessThan(2)
})

test('coming back to a long conversation shows only its end again', async ({ page }) => {
  await page.goto('/?scene=still#/conversa/agenda')
  const messages = page.locator('article')
  for (let i = 0; i < 3; i++) {
    const count = await messages.count()
    await page.locator('[data-scroller]').evaluate((scroller) => (scroller.scrollTop = 0))
    await expect.poll(() => messages.count()).toBeGreaterThan(count)
  }
  await page.getByRole('link', { name: 'Atualizar dependências' }).click()
  await page.getByRole('link', { name: 'Tela de agenda no celular' }).click()
  await expect(page.getByText('Pedido 200')).toBeInViewport()
  expect(await messages.count()).toBeLessThanOrEqual(45)
})

test('a new conversation starts with the chosen agents', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  await openNewConversation(page)
  const dialog = page.getByRole('dialog', { name: 'Nova conversa' })
  // The latest team comes chosen.
  for (const name of ['Nina', 'Ivo']) await dialog.getByRole('button', { name: `Remover ${name}` }).click()
  await dialog.getByRole('combobox', { name: 'Adicionar bot' }).selectOption({ label: 'Dora' })
  await dialog.getByRole('textbox', { name: 'O que você precisa' }).fill('Desenha a tela de login')
  await page.keyboard.press('Enter')
  await expect(dialog).toHaveCount(0)
  await expect(page.getByRole('heading', { level: 1, name: 'Desenha a tela de login' })).toBeVisible()
  await expect(page.getByText('Deixo o botão desligado')).toBeVisible()
  await expect(page.getByRole('link', { name: 'Desenha a tela de login' })).toHaveAttribute('aria-current', 'page')
  await page.goBack()
  await expect(dialog).toHaveCount(0)
})

test('the dialog keeps what was typed, calls with @ and gives the focus back', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  const open = addButton(page)
  await openNewConversation(page)
  const dialog = page.getByRole('dialog', { name: 'Nova conversa' })
  const request = dialog.getByRole('textbox', { name: 'O que você precisa' })
  await expect(request).toBeFocused()
  await request.pressSequentially('Avisa o cliente, @to')
  await page.keyboard.press('Enter')
  await expect(request).toHaveValue('Avisa o cliente, @Tobias ')
  await expect(dialog.getByRole('button', { name: 'Remover Tobias' })).toBeVisible()

  // The first Escape puts the list away, the next one the dialog.
  await request.pressSequentially('@')
  await page.keyboard.press('Escape')
  await expect(dialog.getByRole('listbox')).toHaveCount(0)
  await expect(dialog).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(dialog).toHaveCount(0)
  await expect(page).not.toHaveURL(/nova/)
  await expect(open).toBeFocused()

  await openNewConversation(page)
  await expect(request).toHaveValue('Avisa o cliente, @Tobias @')
})

test('the address of a new conversation opens the dialog, and closing it goes home', async ({ page }) => {
  await page.goto('/?scene=still#/nova')
  const dialog = page.getByRole('dialog', { name: 'Nova conversa' })
  await dialog.getByRole('button', { name: 'Cancelar' }).click()
  await expect(dialog).toHaveCount(0)
  await expect(page).toHaveURL(/#\/$/)
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(/^(Bom dia|Boa tarde|Boa noite)/)
})

test('a file chosen for a new conversation goes with it', async ({ page }) => {
  await page.goto('/?scene=still#/nova')
  const dialog = page.getByRole('dialog', { name: 'Nova conversa' })
  await dialog.locator('input[type=file]').setInputFiles({ name: 'nota.txt', mimeType: 'text/plain', buffer: Buffer.alloc(3000) })
  await expect(dialog.getByRole('button', { name: 'Remover nota.txt' })).toBeVisible()
  await dialog.getByRole('textbox', { name: 'O que você precisa' }).fill('Leia a nota')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('listitem').filter({ hasText: 'nota.txt' })).toContainText('3 KB')
})

test('a draft waits in its own conversation', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  await composer(page).fill('rascunho')
  await page.getByRole('link', { name: 'Atualizar dependências' }).click()
  await expect(composer(page)).toHaveValue('')
  await page.getByRole('link', { name: 'Pix cobrado em dobro' }).click()
  await expect(composer(page)).toHaveValue('rascunho')
})

test('attached files show up in the list', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  await page.locator('input[type=file]').setInputFiles({ name: 'nota.txt', mimeType: 'text/plain', buffer: Buffer.alloc(3000) })
  await expect(page.getByRole('listitem').filter({ hasText: 'nota.txt' })).toContainText('3 KB')
})

test('on the phone, one screen at a time', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=still#/conversas')
  await page.getByRole('link', { name: /Pix cobrado em dobro/ }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Pix cobrado em dobro' })).toBeVisible()
  await page.getByRole('link', { name: 'Voltar' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Conversas' })).toBeVisible()
})

test('speaks English to who does', async ({ browser }) => {
  const page = await browser.newPage({ locale: 'en-US' })
  await page.goto('/?scene=still#/conversas')
  await expect(page.getByRole('button', { name: 'Authorize', exact: true })).toBeVisible()
  await page.close()
})

test('typing @ lists who can be called, and the arrows and Enter bring someone in', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  await composer(page).pressSequentially('Avisa o cliente, @')
  const options = page.getByRole('listbox', { name: 'Acionar bot' }).getByRole('option')
  await expect(options).toHaveText([/Nina.*Espera você/s, /Ivo.*Trabalhando/s, /Tobias.*Entra na conversa/s, /Dora.*Entra na conversa/s, /@todos/])
  await page.keyboard.press('ArrowUp')
  await expect(options.nth(4)).toHaveAttribute('aria-selected', 'true')
  await page.keyboard.press('ArrowUp')
  await page.keyboard.press('ArrowUp')
  await page.keyboard.press('Enter')
  await expect(composer(page)).toHaveValue('Avisa o cliente, @Tobias ')
  await expect(options).toHaveCount(0)

  await page.keyboard.press('Enter')
  await expect(page.getByText('Nina, Ivo e Tobias em agenda-facil')).toBeVisible()
  await expect(page.getByText('A integração fica separada do pagamento')).toBeVisible()
})

test('the list narrows, says when nobody has that name, and Escape puts it away', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  const options = page.getByRole('option')
  await page.getByRole('button', { name: 'Acionar bot' }).click()
  await expect(options).toHaveCount(5)
  await composer(page).pressSequentially('do')
  await expect(options).toHaveText([/Dora/])
  await options.click()
  await expect(composer(page)).toHaveValue('@Dora ')
  await expect(composer(page)).toBeFocused()

  await composer(page).pressSequentially('@zeca')
  await expect(page.getByText('Ninguém se chama “zeca”')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.getByText('Ninguém se chama “zeca”')).toHaveCount(0)
  await composer(page).pressSequentially('s @')
  await expect(options).toHaveCount(5)
})

test('the way back to the end says who waits, then who writes, and then nothing', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 480 })
  await page.goto('/?scene=still#/conversas')
  const goUp = async () => {
    await page.locator('[data-scroller]').hover()
    await page.mouse.wheel(0, -2000)
  }
  const card = page.getByRole('region', { name: 'Nina solicita: executar um comando' })
  await expect(page.getByRole('button', { name: 'Ir para o fim' })).toHaveCount(0)
  await goUp()
  await page.getByRole('main').getByRole('button', { name: 'Nina espera você' }).click()
  await expect(card.getByRole('button', { name: 'Autorizar' })).toBeInViewport()
  await expect(card.getByRole('button', { name: 'Autorizar' })).toBeFocused()

  await card.getByRole('button', { name: 'Autorizar' }).click()
  await expect(card).toHaveCount(0)
  await expect(page.getByText('nada mais mudou no projeto.')).toBeVisible()
  await goUp()
  await page.getByRole('button', { name: 'Ivo está escrevendo' }).click()
  await expect.poll(() => distanceFromEnd(page)).toBeLessThan(2)
  await expect(composer(page)).toBeFocused()

  // The page stays, so the conversation before is there for a moment.
  await page.goto('/?scene=still#/conversa/agenda')
  await expect(page.getByRole('heading', { level: 1, name: 'Tela de agenda no celular' })).toBeVisible()
  await expect(page.locator('article').last()).toBeInViewport()
  await page.locator('[data-scroller]').hover()
  await page.mouse.wheel(0, -600)
  const toEnd = page.getByRole('button', { name: 'Ir para o fim' })
  await toEnd.click()
  await expect.poll(() => distanceFromEnd(page)).toBeLessThan(2)
  await expect(toEnd).toHaveCount(0)
})

test('with fingers, a tap calls someone and the request can be allowed for the whole conversation', async ({ browser }) => {
  const page = await browser.newPage({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true })
  await page.goto('/?scene=still#/conversa/pix')
  const card = page.getByRole('region', { name: 'Nina solicita: executar um comando' })
  await expect(card.getByText('A correção passou nos 38 testes.')).toBeVisible()

  await composer(page).tap()
  await composer(page).pressSequentially('@')
  await expect(page.getByRole('option')).toHaveCount(5)
  await expect(page.getByRole('option', { selected: true })).toHaveCount(0)
  await page.getByRole('option', { name: 'Tobias' }).tap()
  await expect(composer(page)).toHaveValue('@Tobias ')

  await card.getByRole('button', { name: 'Sempre nesta conversa' }).tap()
  await expect(card).toHaveCount(0)
  await page.close()
})
