import { expect, test } from '@playwright/test'
import { recorded, speak } from '../talking'
import { composer, RealServer, talkingTo } from './server'

test('the voice is turned on, something is said and the answer is listened to', async ({ page }) => {
  const server = await RealServer.start(undefined, { voice: true })
  try {
    await talkingTo(page, server)

    await page.getByRole('button', { name: 'Falar' }).click()
    await recorded(page)
    await page.getByRole('button', { name: 'Pôr no campo' }).click()
    await expect(composer(page)).toHaveValue('Lembra de pagar a conta de luz sexta.')
    await composer(page).fill('')

    await speak(page)
    await expect(page.getByText('Lembra de pagar a conta de luz sexta.')).toBeVisible()
    await page.getByRole('button', { name: 'Ouvir' }).click()
    await expect(page.getByRole('button', { name: 'Pausar' })).toBeVisible()
    await page.reload()
    await page.getByRole('button', { name: 'Tocar o áudio' }).click()
    await expect(page.getByRole('button', { name: 'Pausar' })).toBeVisible()
  } finally {
    await server.remove()
  }
})
