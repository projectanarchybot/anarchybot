import { expect, test, type Page } from '@playwright/test'
import { withoutPictures } from '../playwright.config'

// The long conversation here is one the recorder of traces takes seconds to picture.
test.use({ trace: withoutPictures })

const field = (page: Page) => page.getByRole('combobox', { name: 'Buscar nas conversas' })
const results = (page: Page) => page.getByRole('option')
const marked = (page: Page) => page.locator('article[data-found]')

async function search(page: Page, text: string) {
  // The keys are only heard once the screen is there.
  await expect(page.locator('article').first()).toBeVisible()
  await page.keyboard.press('Control+k')
  await field(page).fill(text)
}

test('the keys open it, words are found without accents, and Enter goes to the message', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  await search(page, 'cobranca')
  await expect(results(page).first()).toContainText('Pix cobrado em dobro')
  await expect(results(page).first().locator('strong')).toHaveText('cobrança')
  await expect(results(page).first()).toHaveAttribute('aria-selected', 'true')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(marked(page)).toContainText('identificador novo')
  await expect(marked(page)).toBeFocused()
  await expect(marked(page)).toHaveCount(0)
})

test('a message older than what was loaded is brought, shown and marked, in another conversation', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  await page.getByRole('button', { name: 'Buscar' }).click()
  await field(page).fill('pedido 1:')
  await expect(results(page)).toHaveCount(1)
  await results(page).click()
  // Bringing the whole of the long conversation takes a slow machine more than the usual wait. How fast it is has its own test.
  await expect(page.getByRole('heading', { level: 1, name: 'Tela de agenda no celular' })).toBeVisible({ timeout: 12_000 })
  await expect(marked(page)).toContainText('Pedido 1: ajusta')
  // The mark goes away by itself, and the message stays.
  await expect(page.locator('article').filter({ hasText: 'Pedido 1: ajusta' })).toBeInViewport()
})

test('the arrows choose, the project narrows, and a result of another project takes there', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  await search(page, 'a')
  const first = results(page).first()
  await expect(first).toHaveAttribute('aria-selected', 'true')
  await field(page).press('ArrowDown')
  await expect(results(page).nth(1)).toHaveAttribute('aria-selected', 'true')
  await field(page).press('ArrowUp')
  await field(page).press('ArrowUp')
  await expect(results(page).last()).toHaveAttribute('aria-selected', 'true')

  await field(page).fill('vitrine')
  await expect(results(page)).toContainText(['Vitrine nova'])
  await page.getByRole('radio', { name: 'Este projeto' }).check()
  await expect(page.getByRole('dialog').getByRole('status')).toContainText('Nada encontrado')
  // Where to look, not what to show, which has a "Tudo" of its own.
  await page.getByRole('radiogroup', { name: 'Onde buscar' }).getByRole('radio', { name: 'Tudo' }).check()
  await results(page).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Vitrine nova' })).toBeVisible()
  await expect(page.getByRole('button', { name: /^Projeto loja-da-ana/ })).toBeVisible()
})

test('text found is only text, and closing gives the focus back', async ({ page }) => {
  await page.goto('/?scene=hostile#/conversas')
  const open = page.getByRole('button', { name: 'Buscar' })
  await open.click()
  await field(page).fill('onerror')
  await expect(results(page)).toContainText(['<img src=x onerror='])
  await expect(page.getByRole('dialog').locator('img, script, iframe')).toHaveCount(0)
  await page.getByRole('button', { name: 'Limpar' }).click()
  await expect(field(page)).toHaveValue('')
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(open).toBeFocused()
})

test('on the phone it takes the screen, from the list of conversations', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=still#/conversas')
  await page.getByRole('button', { name: 'Buscar' }).click()
  await field(page).fill('consulta')
  await results(page).first().click()
  await expect(marked(page)).toBeVisible()
})
