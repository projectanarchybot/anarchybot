import type { Page } from '@playwright/test'

/**
 * Opens the demonstration that goes on by itself, writing slowly: at its own pace the answer is over in half a second,
 * which a busy machine takes only to draw the page.
 */
export async function openLive(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const every = window.setInterval.bind(window)
    window.setInterval = ((run: () => void, ms?: number) => every(run, Math.max(ms ?? 0, 100))) as typeof window.setInterval
  })
  await page.goto('/?scene=live#/conversas')
}
