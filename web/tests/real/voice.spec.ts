import { expect, test, type Page } from '@playwright/test'
import { recorded, speak } from '../talking'
import { composer, RealServer, talkingTo } from './server'

/** The imitated voice lasts half a second, less than a click on a slow machine: the page is watched from before it. */
async function sounds(page: Page, button: string): Promise<void> {
  const sounding = page.waitForFunction(() => document.querySelector('button[aria-label="Pausar"]') !== null)
  await page.getByRole('button', { name: button }).click()
  await sounding
}

test('the voice is turned on, something is said and the answer is listened to', async ({ page }) => {
  const server = await RealServer.start(undefined, { voice: true })
  try {
    await talkingTo(page, server)

    await page.getByRole('button', { name: 'Falar' }).click()
    await recorded(page)
    await page.getByRole('button', { name: 'Colocar no campo' }).click()
    await expect(composer(page)).toHaveValue('Lembra de pagar a conta de luz sexta.')
    await composer(page).fill('')

    await speak(page)
    await expect(page.getByText('Lembra de pagar a conta de luz sexta.')).toBeVisible()
    await sounds(page, 'Ouvir')
    await page.reload()
    await sounds(page, 'Tocar o áudio')
  } finally {
    await server.remove()
  }
})
