import { expect, type Page } from '@playwright/test'

/** Leaves a bill where `sw.js` leaves what is shared to the program, and opens what asks about it. */
export async function shareBill(page: Page): Promise<void> {
  await page.evaluate(async () => {
    const cache = await caches.open('shared')
    const headers = { 'content-type': 'application/pdf', 'x-name': 'conta-de-luz.pdf' }
    await cache.put('/shared/0', new Response(new Uint8Array(215_040), { headers }))
    location.hash = '#/compartilhar'
  })
  await expect(page.getByRole('dialog', { name: 'O que faço com isto?' })).toContainText('conta-de-luz.pdf')
}
