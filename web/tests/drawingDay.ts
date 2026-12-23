import type { Page } from '@playwright/test'

/** The hour of the drawings, on a device that has not yet seen what the bots ended. */
export async function atDrawingHour(page: Page): Promise<void> {
  await page.clock.setFixedTime(new Date('2026-12-22T09:41:00-03:00'))
  await page.addInitScript(() => localStorage.setItem('anarchy.seen', JSON.stringify({ since: 0, agents: [] })))
}
