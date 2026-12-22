import type { Page } from '@playwright/test'

/** The app the demo shows in the preview. Nothing listens at its address, so the test answers in its place. */
export async function demoApp(page: Page): Promise<void> {
  const body = `<!doctype html><html lang="pt-BR"><title>Pagar consulta</title><meta name="viewport" content="width=device-width">
<style>body{margin:24px;font:14px system-ui;color:#17181b}button{width:100%;padding:16px;border:0;border-radius:99px;background:#0e7a4c;color:#fff;font:600 14px system-ui}</style>
<main><h1>Pagar consulta</h1><p>Quinta, 26 de dezembro, 15:00</p><p>R$ 120,00</p><button type="button">Copiar código Pix</button></main></html>`
  await page.route('http://127.0.0.1:4174/**', (route) => route.fulfill({ contentType: 'text/html; charset=utf-8', body }))
}
