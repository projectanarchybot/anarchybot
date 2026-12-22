import { expect, test, type Page } from '@playwright/test'

const composer = (page: Page) => page.getByRole('textbox', { name: 'Escreva para o time' })
const distanceFromEnd = (page: Page) =>
  page.locator('[data-scroller]').evaluate((scroller) => scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight)

test('an answer arrives, ends and leaves no pill behind', async ({ page }) => {
  await page.goto('/')
  await expect(page.getByText('Ivo revisando')).toBeVisible()
  await expect(page.getByText('Pode enviar.')).toBeVisible()
  await expect(page.getByText('Ivo terminou', { exact: true }).last()).toBeVisible()
  await expect(page.locator('.caret')).toHaveCount(0)
  await expect(page.getByText('Ivo terminou', { exact: true })).toHaveCount(0, { timeout: 6000 })
})

test('Enter sends, Shift+Enter breaks the line, and the called agents answer in turn', async ({ page }) => {
  await page.goto('/?scene=still')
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
  await page.goto('/?scene=still')
  const card = page.getByRole('region', { name: 'Nina quer enviar o código' })
  await card.getByRole('button', { name: 'Autorizar' }).click()
  await expect(card.getByRole('button', { name: 'Enviando sua resposta' })).toBeVisible()
  await expect(card.getByRole('button', { name: 'Autorizado' })).toBeVisible()
  await expect(card).toHaveCount(0)
  await expect(page.getByRole('listitem').filter({ hasText: 'git push origin corrige-pix' })).toBeVisible()
  await expect(page.getByRole('link', { name: 'Pix cobrado em dobro' })).not.toContainText('espera você')
})

test('refusing marks the step as not done', async ({ page }) => {
  await page.goto('/?scene=still')
  await page.getByRole('button', { name: 'Recusar' }).click()
  const step = page.getByRole('listitem').filter({ hasText: 'git push origin corrige-pix' })
  await expect(step.getByRole('img', { name: 'Não feito' })).toBeVisible()
})

test('stopping keeps what was written and offers to continue', async ({ page }) => {
  await page.goto('/?scene=still')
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
  await page.goto('/?scene=still')
  const open = page.getByRole('button', { name: 'Ver código' })
  await open.click()
  const drawer = page.getByRole('dialog', { name: 'Mudanças de Nina' })
  await drawer.getByRole('button', { name: 'Arquivo inteiro' }).click()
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
  await page.goto('/?scene=still')
  await composer(page).fill('@Nina, explica')
  await composer(page).press('Enter')
  await expect(page.getByText('Depois rodo os testes')).toBeVisible()
  expect(await distanceFromEnd(page)).toBeLessThan(2)

  await composer(page).fill('@Nina, de novo')
  await composer(page).press('Enter')
  await expect(page.getByText('Nina trabalhando').last()).toBeVisible()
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
  await page.goto('/?scene=still')
  await page.getByRole('link', { name: 'Nova conversa' }).click()
  // The box itself is drawn by us, so a person presses the card around it.
  for (const name of ['Nina', 'Ivo', 'Dora']) await page.locator('label', { hasText: name }).click()
  await expect(page.getByRole('checkbox', { checked: true })).toHaveCount(1)
  await page.getByRole('textbox', { name: 'Nova conversa' }).fill('Desenha a tela de login')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { level: 1, name: 'Desenha a tela de login' })).toBeVisible()
  await expect(page.getByText('Deixo o botão desligado')).toBeVisible()
  await expect(page.getByRole('link', { name: 'Desenha a tela de login' })).toHaveAttribute('aria-current', 'page')
})

test('a draft waits in its own conversation', async ({ page }) => {
  await page.goto('/?scene=still')
  await composer(page).fill('rascunho')
  await page.getByRole('link', { name: 'Atualizar dependências' }).click()
  await expect(composer(page)).toHaveValue('')
  await page.getByRole('link', { name: 'Pix cobrado em dobro' }).click()
  await expect(composer(page)).toHaveValue('rascunho')
})

test('attached files show up in the list', async ({ page }) => {
  await page.goto('/?scene=still')
  await page.locator('input[type=file]').setInputFiles({ name: 'nota.txt', mimeType: 'text/plain', buffer: Buffer.alloc(3000) })
  await expect(page.getByRole('listitem').filter({ hasText: 'nota.txt' })).toContainText('3 KB')
})

test('on the phone, one screen at a time', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=still')
  await page.getByRole('link', { name: /Pix cobrado em dobro/ }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Pix cobrado em dobro' })).toBeVisible()
  await page.getByRole('link', { name: 'Voltar' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'agenda-facil' })).toBeVisible()
})

test('speaks English to who does', async ({ browser }) => {
  const page = await browser.newPage({ locale: 'en-US' })
  await page.goto('/?scene=still')
  await expect(page.getByRole('button', { name: 'Authorize', exact: true })).toBeVisible()
  await page.close()
})
