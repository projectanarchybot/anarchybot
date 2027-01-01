import { expect, test, type Page } from '@playwright/test'
import { problemsOf } from './problems'

const PIX = 'Pix cobrado em dobro'
const title = (page: Page, name: string) => page.getByRole('heading', { level: 1, name })
const listed = (page: Page, name: string) => page.getByRole('link', { name: new RegExp(name) })

async function choose(page: Page, item: string | RegExp): Promise<void> {
  await page.getByRole('button', { name: 'Mais opções' }).click()
  await page.getByRole('button', { name: item }).click()
}

test('the name of a conversation changes where it is written', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still#/conversas')
  await choose(page, 'Mudar o nome')
  const dialog = page.getByRole('dialog', { name: 'Mudar o nome' })
  await expect(dialog.getByRole('textbox', { name: 'Nome' })).toHaveValue(PIX)
  await expect(dialog.getByRole('textbox', { name: 'Nome' })).toBeFocused()
  await page.keyboard.press('ControlOrMeta+a')
  await page.keyboard.type('Cobrança repetida')
  await page.keyboard.press('Enter')
  await expect(dialog).toHaveCount(0)
  await expect(title(page, 'Cobrança repetida')).toBeVisible()
  await expect(listed(page, 'Cobrança repetida')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Mais opções' })).toBeFocused()
  expect(problems).toEqual([])
})

test('a conversation is deleted only after asking', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still#/conversa/pix')
  await choose(page, 'Apagar conversa')
  const dialog = page.getByRole('dialog', { name: `Apagar “${PIX}”?` })
  await expect(dialog).toContainText('O que os bots mudaram no projeto continua lá.')
  await page.keyboard.press('Enter')
  await expect(dialog).toHaveCount(0)
  await expect(title(page, PIX)).toBeVisible()

  await choose(page, 'Apagar conversa')
  await dialog.getByRole('button', { name: 'Apagar', exact: true }).click()
  await expect(title(page, PIX)).toHaveCount(0)
  await expect(listed(page, PIX)).toHaveCount(0)
  await expect(page).not.toHaveURL(/conversa\/pix/)
  expect(problems).toEqual([])
})

for (const [device, viewport] of [
  ['phone', { width: 390, height: 844 }],
  ['tablet', { width: 1024, height: 768 }],
] as const) {
  test(`on the ${device}, the menu leads to the attachments`, async ({ page }) => {
    await page.setViewportSize(viewport)
    await page.goto('/?scene=still#/conversa/pix')
    await choose(page, /^Anexos/)
    const sheet = page.getByRole('dialog', { name: 'Anexos' })
    // A press on it while it still rises may land where the button no longer is.
    await sheet.evaluate((dialog) => Promise.all(dialog.getAnimations().map(({ finished }) => finished)))
    const chooser = page.waitForEvent('filechooser')
    await sheet.getByRole('button', { name: 'Anexar' }).click()
    await (await chooser).setFiles({ name: 'nota.txt', mimeType: 'text/plain', buffer: Buffer.alloc(3000) })
    await expect(sheet.getByRole('listitem').filter({ hasText: 'nota.txt' })).toContainText('3 KB')
    await sheet.getByRole('button', { name: 'Remover nota.txt' }).click()
    await expect(sheet.getByRole('link', { name: 'nota.txt' })).toHaveCount(0)
    await page.keyboard.press('Escape')
    await expect(sheet).toHaveCount(0)
  })
}

test('a file dropped outside the conversation does not take the page away', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  await expect(title(page, PIX)).toBeVisible()
  const refused = await page.evaluate(() => {
    const dataTransfer = new DataTransfer()
    dataTransfer.items.add(new File(['conteudo'], 'nota.txt'))
    // False when someone on the way told the browser not to open it.
    return ['dragover', 'drop'].map((type) => !document.body.dispatchEvent(new DragEvent(type, { dataTransfer, bubbles: true, cancelable: true })))
  })
  expect(refused).toEqual([true, true])
})
