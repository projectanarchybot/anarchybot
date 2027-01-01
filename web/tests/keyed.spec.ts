/** A connector of a service that is only looked at, by its key, over the demo, which imitates it. */

import { expect, test, type Page } from '@playwright/test'
import { emptySettings } from '../src/lib/demo/settings'
import { Server, workspace } from './imitated'
import { dialog } from './named'
import { card } from './regions'

async function open(page: Page, path = '/?scene=still#/configuracoes/conectores') {
  await page.goto(path)
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
}

const connectors = (page: Page) => card(page, 'Adicionados por você')
const addOne = (page: Page) => page.getByRole('button', { name: 'Adicionar o seu' })

/** Opens "Adicionar o seu" and turns it to "Só consultar". */
async function looking(page: Page) {
  await open(page)
  await addOne(page).click()
  await dialog(page, 'Adicionar o seu').getByRole('radio', { name: 'Só consultar' }).check()
}

/** Chooses a ready service and types its key. */
async function typedKey(page: Page, key: string, service = 'Hostinger') {
  await looking(page)
  await dialog(page, 'Adicionar o seu').getByRole('button', { name: new RegExp(`^${service}`) }).click()
  const form = dialog(page, service)
  await form.getByLabel('Chave', { exact: true }).fill(key)
  return form
}

const save = (form: ReturnType<typeof dialog>) => form.getByRole('button', { name: 'Salvar' }).click()

test('with tools stays chosen and as it was, and only looking waits for a choice', async ({ page }) => {
  await open(page)
  await addOne(page).click()
  const form = dialog(page, 'Adicionar o seu')
  await expect(form.getByRole('radio', { name: 'Com ferramentas' })).toBeChecked()
  await expect(form.getByRole('textbox', { name: 'Nome' })).toBeFocused()
  await expect(form.getByRole('textbox', { name: 'Endereço' })).toBeVisible()

  await form.getByRole('radio', { name: 'Só consultar' }).check()
  await expect(form).toContainText('O bot apenas consulta. Não altera, não paga e não vê a chave.')
  await expect(form.getByRole('button', { name: /^(Hostinger|Cloudflare|DigitalOcean|Asaas|Outro serviço)/ })).toHaveCount(5)
  await expect(form.getByRole('button', { name: 'Salvar' })).toHaveCount(0)

  await form.getByRole('radio', { name: 'Com ferramentas' }).check()
  await expect(form.getByRole('textbox', { name: 'Endereço' })).toBeVisible()
  await expect(form.getByRole('button', { name: 'Salvar' })).toBeVisible()
})

test('a ready service is added with the keyboard alone, and its key never comes back', async ({ page }) => {
  await open(page)
  await addOne(page).press('Enter')
  const picker = dialog(page, 'Adicionar o seu')
  await picker.getByRole('radio', { name: 'Com ferramentas' }).focus()
  await page.keyboard.press('ArrowRight')
  await picker.getByRole('button', { name: /^Hostinger/ }).press('Enter')

  const form = dialog(page, 'Hostinger')
  await expect(form.getByLabel('Chave', { exact: true })).toBeFocused()
  await expect(form.getByLabel('Chave', { exact: true })).toHaveAccessibleDescription(/Crie uma na sua conta/)
  const link = form.getByRole('link', { name: 'Pegar a chave na Hostinger' })
  await expect(link).toHaveAttribute('href', 'https://hpanel.hostinger.com/profile/api')
  await expect(link).toHaveAttribute('rel', 'noopener noreferrer')
  await expect(form.getByRole('switch')).toHaveCount(4)
  for (const read of await form.getByRole('switch').all()) await expect(read).toBeChecked()

  await page.keyboard.type('minha-chave-123')
  await page.keyboard.press('Enter')
  await expect(form).toHaveCount(0)
  await expect(connectors(page)).toContainText('Só consulta, 4 coisas')
  await expect(page.getByText('minha-chave-123')).toHaveCount(0)

  await connectors(page).getByRole('button', { name: /^Hostinger/ }).click()
  await expect(dialog(page, 'Conector').getByLabel('Chave', { exact: true })).toHaveValue('')
})

test('back returns to the list, on the one that was chosen', async ({ page }) => {
  const form = await typedKey(page, 'qualquer', 'Asaas')
  await form.getByRole('button', { name: 'Voltar' }).press('Enter')
  await expect(dialog(page, 'Adicionar o seu').getByRole('button', { name: /^Asaas/ })).toBeFocused()
})

test('a key refused is said at the field, which keeps it and has the focus', async ({ page }) => {
  const form = await typedKey(page, 'chave-errada')
  await save(form)
  const field = form.getByLabel('Chave', { exact: true })
  await expect(form.getByRole('alert')).toHaveText('A Hostinger recusou esta chave. Verifique se a copiou inteira ou crie outra.')
  await expect(field).toHaveAttribute('aria-invalid', 'true')
  await expect(field).toHaveValue('chave-errada')
  await expect(field).toBeFocused()
  await expect(form.getByRole('switch')).toHaveCount(0)
  await expect(form.getByRole('link', { name: 'Pegar a chave na Hostinger' })).toBeVisible()

  await field.fill('outra-chave')
  await expect(form.getByRole('alert')).toHaveCount(0)
  await save(form)
  await expect(form).toHaveCount(0)
})

test('what does not work is turned off and says why, and the rest is saved', async ({ page }) => {
  const form = await typedKey(page, 'chave-parcial')
  await save(form)
  await expect(form.getByRole('status')).toHaveText('3 de 4 funcionam')
  await expect(form.getByRole('switch', { name: /^Servidores/ })).not.toBeChecked()
  await expect(form).toContainText('Esta chave não deixa ver')
  await expect(form).toContainText('Salve assim ou cole outra chave.')

  await save(form)
  await expect(form).toHaveCount(0)
  await expect(connectors(page)).toContainText('Só consulta, 3 coisas')
})

test('another key brings back what was turned off', async ({ page }) => {
  const form = await typedKey(page, 'chave-parcial')
  await save(form)
  await form.getByLabel('Chave', { exact: true }).fill('chave-inteira')
  await expect(form.getByRole('switch', { name: /^Servidores/ })).toBeChecked()
  await expect(form.getByRole('status')).toHaveText('O que o bot pode ver')
})

test('a service that does not answer loses nothing and is tried again', async ({ page }) => {
  const form = await typedKey(page, 'chave-fora')
  await save(form)
  await expect(form.getByRole('alert')).toHaveText('A Hostinger não respondeu. Confira o endereço ou tente mais tarde.')
  await expect(form.getByLabel('Chave', { exact: true })).toHaveValue('chave-fora')
  await form.getByRole('button', { name: 'Tentar novamente' }).click()
  await expect(form.getByRole('alert')).toBeVisible()
  await expect(connectors(page)).not.toContainText('Só consulta')
})

test('while it tries the button says so and is not sent twice', async ({ page }) => {
  const form = await typedKey(page, 'chave-lenta')
  await save(form)
  const button = form.getByRole('button', { name: 'Testando' })
  await expect(button).toHaveAttribute('aria-disabled', 'true')
  await expect(form.getByRole('status')).toHaveText('Testando a chave')
  await button.click({ force: true })
  await expect(form).toHaveCount(0)
  await expect(connectors(page).getByRole('button', { name: /^Hostinger/ })).toHaveCount(1)
})

test('closed while it tries, nothing is saved', async ({ page }) => {
  const form = await typedKey(page, 'chave-lenta')
  await save(form)
  await expect(form.getByRole('button', { name: 'Testando' })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(form).toHaveCount(0)
  // Longer than the demo takes to answer.
  await page.waitForTimeout(2000)
  await expect(connectors(page)).not.toContainText('Hostinger')
})

test('a key that stopped working is replaced from its row', async ({ page }) => {
  const added = await typedKey(page, 'chave-vence', 'Asaas')
  await save(added)
  await expect(connectors(page)).toContainText('Recusou a chave')
  await expect(connectors(page).getByRole('switch', { name: 'Ativar Asaas' })).toHaveCount(0)

  await connectors(page).getByRole('button', { name: 'Trocar: Asaas' }).press('Enter')
  const form = dialog(page, 'Conector')
  await expect(form.getByRole('alert')).toContainText('A Asaas recusou esta chave.')
  await expect(form.getByLabel('Chave', { exact: true })).toBeFocused()
  await page.keyboard.type('chave-nova')
  await page.keyboard.press('Enter')
  await expect(form).toHaveCount(0)
  await expect(connectors(page)).toContainText('Só consulta, 2 coisas')
})

test('another service is described by the person', async ({ page }) => {
  await looking(page)
  await dialog(page, 'Adicionar o seu').getByRole('button', { name: /^Outro serviço/ }).click()
  const form = dialog(page, 'Outro serviço')
  await expect(form.getByRole('textbox', { name: 'Nome' })).toBeFocused()
  await form.getByRole('textbox', { name: 'Nome' }).fill('Internet de casa')
  await form.getByRole('textbox', { name: 'Endereço' }).fill('http://api.exemplo.com')
  await form.getByLabel('Chave', { exact: true }).fill('abc')
  await form.getByRole('textbox', { name: 'O que é' }).fill('Faturas')
  await form.getByRole('textbox', { name: 'Caminho' }).fill('v1/faturas')
  await save(form)
  await expect(form.getByRole('alert')).toHaveText('O endereço começa com https://')

  await form.getByRole('textbox', { name: 'Endereço' }).fill('https://api.exemplo.com')
  await expect(form).toContainText('/v1/faturas')
  await form.getByRole('button', { name: 'Adicionar' }).click()
  await form.getByRole('textbox', { name: 'O que é' }).fill('Plano')
  await form.getByRole('textbox', { name: 'Caminho' }).fill('/v1/plano')
  await form.getByRole('button', { name: 'Adicionar' }).click()

  await form.getByRole('button', { name: 'Mais em Plano' }).click()
  await page.getByRole('button', { name: 'Remover' }).click()
  await expect(form).not.toContainText('/v1/plano')

  await form.getByText('Mais opções').click()
  await form.getByRole('textbox', { name: 'Nome do cabeçalho da chave' }).fill('x-chave')
  await save(form)
  await expect(form).toHaveCount(0)
  await expect(connectors(page)).toContainText('Só consulta, 1 coisa')

  await connectors(page).getByRole('button', { name: /^Internet de casa/ }).click()
  const kept = dialog(page, 'Conector')
  await expect(kept.getByRole('textbox', { name: 'Endereço' })).toHaveValue('https://api.exemplo.com')
  await expect(kept).toContainText('/v1/faturas')
  await expect(kept.getByRole('textbox', { name: 'Nome do cabeçalho da chave' })).toHaveValue('x-chave')
})

test('another service that does not answer marks the address', async ({ page }) => {
  await looking(page)
  await dialog(page, 'Adicionar o seu').getByRole('button', { name: /^Outro serviço/ }).click()
  const form = dialog(page, 'Outro serviço')
  await form.getByRole('textbox', { name: 'Nome' }).fill('Internet de casa')
  await form.getByRole('textbox', { name: 'Endereço' }).fill('https://api.exemplo.com')
  await form.getByLabel('Chave', { exact: true }).fill('chave-fora')
  await form.getByRole('textbox', { name: 'O que é' }).fill('Faturas')
  await form.getByRole('textbox', { name: 'Caminho' }).fill('/v1/faturas')
  await save(form)
  await expect(form.getByRole('alert')).toHaveText('“Internet de casa” não respondeu. Confira o endereço ou tente mais tarde.')
  await expect(form.getByRole('textbox', { name: 'Endereço' })).toBeFocused()
  await expect(form.getByRole('textbox', { name: 'Endereço' })).toHaveAttribute('aria-invalid', 'true')
  await expect(form).toContainText('/v1/faturas')
})

for (const [device, size] of [
  ['a telephone', { width: 390, height: 844 }],
  // A window of 1280 by 800 at twice its size.
  ['200% of zoom', { width: 640, height: 400 }],
] as const) {
  test(`on ${device} a key is pasted and saved without going sideways`, async ({ page }) => {
    await page.setViewportSize(size)
    await open(page)
    await addOne(page).click()
    await dialog(page, 'Adicionar o seu').getByRole('radio', { name: 'Só consultar' }).check()
    await dialog(page, 'Adicionar o seu').getByRole('button', { name: /^Hostinger/ }).click()
    const form = dialog(page, 'Hostinger')
    await form.getByLabel('Chave', { exact: true }).fill('chave-parcial')
    await save(form)
    await expect(form.getByRole('status')).toHaveText('3 de 4 funcionam')
    // Only what scrolls or cuts can go sideways: the window itself and what scrolls inside it.
    const sideways = await form.evaluate((node) =>
      [node, ...node.querySelectorAll('div')]
        .filter((one) => getComputedStyle(one).overflowX !== 'visible' && one.scrollWidth > one.clientWidth)
        .map((one) => `${one.tagName} ${one.className} ${one.scrollWidth}>${one.clientWidth}`),
    )
    expect(sideways).toEqual([])
    await save(form)
    await expect(form).toHaveCount(0)
  })
}

for (const scene of ['viewer', 'guest']) {
  test(`who is not the owner has no connectors (${scene})`, async ({ page }) => {
    await open(page, `/?scene=${scene}#/configuracoes/provedores`)
    await expect(connectors(page)).toHaveCount(0)
  })
}

test('a member has no connectors', async ({ page }) => {
  const server = await Server.on(page)
  await page.goto('/#/configuracoes')
  await server.welcome({ ...workspace, me: { id: 'bia', role: 'member' } })
  await server.reply('settings', { settings: emptySettings })
  await page.getByRole('link', { name: /^Dispositivos/ }).click()
  await expect(card(page, 'Acesso')).toBeVisible()
  await expect(page.getByRole('link', { name: /^Conectores/ })).toHaveCount(0)
})
