import { expect, test } from '@playwright/test'
import { openSettings } from './openSettings'
import { card } from './regions'

/** Every address the settings had when they were one page: the section, and the card asked for. */
const OLD = [
  ['modelos', 'Provedores de IA', 'Contas'],
  ['servicos', 'Provedores de IA', 'Outros modelos'],
  ['ferramentas', 'Provedores de IA', 'Outras ferramentas'],
  ['limite', 'Provedores de IA', 'Limite de todos'],
  ['avisos', 'Avisos e sons', 'Notificar sobre'],
  ['cofre', 'Seus dados', 'Cofre'],
  ['senhas', 'Seus dados', 'Senhas dos sites'],
  ['dados', 'Seus dados', 'Seus dados'],
  ['backup', 'Servidor', 'Backup'],
  ['acesso', 'Dispositivos', 'Acesso'],
  ['confianca', 'Permissões', 'Sempre permitido'],
  ['lugar', 'Servidor', 'Acesso de qualquer lugar'],
] as const

for (const width of [1440, 390]) {
  test.describe(`at ${width}`, () => {
    test.use({ viewport: { width, height: 900 } })

    // Catches an address sent in a notice or an e-mail landing somewhere else.
    for (const [address, section, name] of OLD) {
      test(`the old address of ${address} shows its card`, async ({ page }) => {
        await openSettings(page, address)
        await expect(page.getByRole('heading', { level: 1 })).toHaveText(section)
        await expect(card(page, name).first()).toBeFocused()
        await expect(card(page, name).first()).toBeInViewport()
      })
    }

    test('the old addresses of the people and of the connectors lead where they led', async ({ page }) => {
      await openSettings(page, 'pessoas')
      await expect(page.getByRole('heading', { level: 1 })).toHaveText('Pessoas')
      await openSettings(page, 'conectores')
      await expect(page.getByRole('heading', { level: 1 })).toHaveText('Serviços')
    })
  })
}

// Catches a section that is in the list and does not open, or whose name differs from its title.
test('each section of the list opens under its own name', async ({ page }) => {
  // The scene with a main bot, without which there is nobody to suggest anything.
  await openSettings(page, '', 'scene=day')
  const names = ['Perfil', 'Aparência e conversa', 'Avisos e sons', 'Sugestões', 'Permissões', 'Seus dados', 'Dispositivos', 'Provedores de IA', 'Bots', 'Pessoas', 'Servidor']
  for (const name of names) {
    await page.getByRole('main').getByRole('link', { name: new RegExp(`^${name}`) }).click()
    await expect(page.getByRole('heading', { level: 1 })).toHaveText(name)
    if (name !== 'Pessoas') await expect(page.getByRole('navigation', { name: 'Configurações' }).getByRole('link', { name, exact: true })).toHaveAttribute('aria-current', 'page')
    await page.goBack()
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Configurações')
  }
})

// Catches a result of the search that does not say where it is, or does not take the person there.
test('the search says which section each card is in', async ({ page }) => {
  await openSettings(page, '', 'scene=still&voice=on')
  await page.getByRole('searchbox', { name: 'Buscar nas configurações' }).fill('som')
  const result = page.getByRole('button', { name: /^Voz/ })
  await expect(result).toContainText('Aparência e conversa')
  await result.click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Aparência e conversa')
  await expect(card(page, 'Voz')).toBeFocused()
})

// Catches an address of a section the person does not have ending in an empty screen.
test('a section the person does not have says so, and leads back', async ({ page }) => {
  await openSettings(page, 'bots', 'scene=viewer')
  await expect(page.getByText('Esta parte não está disponível para a sua conta.')).toBeVisible()
  await page.getByRole('link', { name: 'Voltar às Configurações' }).click()
  await expect(page).toHaveURL(/#\/configuracoes$/)
})

test('the profile tells the year of the person, and a year just begun says so', async ({ page }) => {
  await openSettings(page, 'perfil')
  await expect(card(page, 'Destaques')).toContainText('Nina')
  await expect(card(page, 'Consumo por bot')).toContainText('48%')
  await expect(page.getByText('Dias consecutivos')).toBeVisible()
})

// Catches results of the search mixed with the whole list of sections, which the drawing replaces.
test('while something is searched, the way in shows only what was found', async ({ page }) => {
  await openSettings(page)
  const profile = page.getByRole('main').getByRole('link', { name: /^Perfil/ })
  const search = page.getByRole('searchbox', { name: 'Buscar nas configurações' })
  await search.fill('gastar')
  await expect(page.getByRole('button', { name: /^Limite de todos/ })).toBeVisible()
  await expect(profile).toHaveCount(0)
  await search.fill('')
  await expect(profile).toBeVisible()
})

// Catches the help in the column drawn as a card whose sentence does not fit it.
test('the help in the column is a row like the others', async ({ page }) => {
  await openSettings(page, 'perfil')
  await expect(page.getByRole('navigation', { name: 'Configurações' }).getByRole('button', { name: 'Ajuda', exact: true })).toBeVisible()
})

// Catches how a section stands being cut in the middle of its sentence.
test('the way in says how each section stands in whole', async ({ page }) => {
  await openSettings(page)
  const said = page.getByRole('main').getByRole('link', { name: /^Provedores de IA/ }).getByText(/US\$/)
  expect(await said.evaluate((line) => line.scrollWidth <= line.clientWidth && line.scrollHeight <= line.clientHeight)).toBe(true)
})

// Catches the choices of the theme squeezing their own title into a thin column on a phone.
test('on a phone the theme is chosen under its title', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await openSettings(page, 'aparencia')
  const [title, choices] = await Promise.all([page.getByRole('heading', { name: 'Tema', exact: true }).boundingBox(), page.getByRole('radiogroup', { name: 'Tema' }).boundingBox()])
  expect(choices!.y).toBeGreaterThanOrEqual(title!.y + title!.height)
})
