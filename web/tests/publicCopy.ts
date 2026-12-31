import type { Page } from '@playwright/test'

/** A copy as the server makes it: no buttons, no names. */
const copy = {
  title: 'Viagem para Recife',
  icon: 'plane',
  changedAt: Date.parse('2026-12-22T09:14:00-03:00'),
  blocks: [
    { id: 2, body: { kind: 'chart', title: 'Para onde vai o dinheiro', unit: 'R$', points: [['Passagem', 842], ['Hotel', 640]] } },
    { id: 3, body: { kind: 'checklist', title: 'Falta fazer', items: [{ text: 'Pagar o hotel', done: true }] } },
  ],
}

/** What a link of a folder gives. */
export const filesCopy = {
  title: 'Viagem',
  files: [
    { id: 'roteiro', name: 'Roteiro de três dias.md', bytes: 1800 },
    { id: 'passagens', name: 'Passagens.pdf', bytes: 248_000 },
  ],
  ticket: 't-1',
}

/** Answers at the address of a link as the server does, with the screen the build made. */
export async function publicCopy(page: Page, password?: string, shown: object = copy): Promise<void> {
  await page.route('**/p/demo', async (route) => {
    if (route.request().method() === 'GET') return route.fulfill({ response: await route.fetch({ url: new URL('/share.html', route.request().url()).href }) })
    const typed = (route.request().postDataJSON() as { password?: string }).password
    if (password === undefined || typed === password) return route.fulfill({ json: shown })
    return route.fulfill({ status: typed === undefined ? 401 : 403 })
  })
}
