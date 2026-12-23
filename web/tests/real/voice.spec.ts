import { expect, test } from '@playwright/test'
import { speak } from '../talking'
import { begin, composer, createAgent, enter, RealServer } from './server'

test('the voice is turned on, something is said and the answer is listened to', async ({ page }) => {
  const server = await RealServer.start(undefined, { voice: true })
  try {
    await enter(page, server)
    await createAgent(page, 'Nina')
    await begin(page, 'echo oi')
    await page.getByRole('button', { name: 'Falar' }).click()
    const dialog = page.getByRole('dialog', { name: 'Voz' })
    await dialog.getByRole('button', { name: 'Baixar e ligar' }).click()
    await expect(dialog.getByText('A voz está ligada.')).toBeVisible()
    await dialog.getByRole('button', { name: 'Voltar' }).click()

    await page.getByRole('button', { name: 'Falar' }).click()
    await expect(page.getByText('0:01')).toBeVisible()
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
