import { expect } from '@playwright/test'
import { enter, test } from './server'

test('what is shared to the installed program is kept by its worker and asked about', async ({ page, server }) => {
  await enter(page, server)
  await page.waitForFunction(() => navigator.serviceWorker.controller !== null)
  await page.evaluate(async () => {
    const form = new FormData()
    form.set('text', 'Comprar pão')
    form.set('file', new File(['leite'], 'lista.txt', { type: 'text/plain' }))
    await fetch('/share', { method: 'POST', body: form, redirect: 'manual' })
    location.hash = '#/compartilhar'
  })
  const dialog = page.getByRole('dialog', { name: 'O que faço com isto?' })
  await expect(dialog).toContainText('lista.txt')
  await expect(dialog).toContainText('Comprar pão')
})
