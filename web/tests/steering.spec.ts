import { expect, test, type Page } from '@playwright/test'
import { composer, QUIET, say } from './steer'

const choice = (page: Page) => page.getByRole('radiogroup', { name: 'Quando dizer' })

/** A conversation where Nina is in the middle of an answer. */
async function whileNinaAnswers(page: Page) {
  await page.goto(QUIET)
  await say(page, '@Nina, explica')
  // The choice comes with something to say.
  await composer(page).fill('e')
  await expect(choice(page)).toBeVisible()
}

test('what is said during an answer is read by who answers, without asking again', async ({ page }) => {
  await whileNinaAnswers(page)
  await expect(choice(page).getByRole('radio', { name: 'Dizer agora' })).toBeChecked()

  await say(page, 'olha também o reembolso')

  await expect(page.getByRole('status').filter({ hasText: 'Nina leu' })).toBeVisible()
})

test('after the answer waits its turn, and the choice is made with the arrows', async ({ page }) => {
  await whileNinaAnswers(page)
  await choice(page).getByRole('radio', { name: 'Dizer agora' }).focus()
  await page.keyboard.press('ArrowRight')
  await expect(choice(page).getByRole('radio', { name: 'Depois da resposta' })).toBeChecked()

  await say(page, '@Nina, e depois o reembolso')

  await expect(page.getByRole('heading', { name: 'Nina' })).toHaveCount(2)
  await expect(page.getByText('Nina leu')).toBeHidden()
})

test('the screen says why an agent answered, and another can be asked instead', async ({ page }) => {
  await page.goto(QUIET)
  await say(page, 'pode revisar isso?')

  await expect(page.getByText('Ivo respondeu porque o pedido combina com “Revisa e testa”')).toBeVisible()
  await page.getByRole('combobox', { name: 'Trocar quem responde' }).selectOption({ label: 'Dora' })
  await expect(page.getByText('Ivo respondeu porque o pedido combina com “Revisa e testa”')).toBeHidden()
})
