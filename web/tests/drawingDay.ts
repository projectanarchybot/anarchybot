import type { Page } from '@playwright/test'

/** The hour of the drawings, on a device that has not yet seen what the bots ended. */
export async function atDrawingHour(page: Page): Promise<void> {
  await page.clock.setFixedTime(new Date('2026-12-22T09:41:00-03:00'))
  await page.addInitScript(() => localStorage.setItem('anarchy.seen', JSON.stringify({ since: 0, agents: [] })))
}

/** The minute after the latest thing the drawings of the care of the server and of the inside of
 * a conversation show, on a device that saw all of it. */
export const atCareHour = (page: Page) => page.clock.setFixedTime(new Date('2026-12-22T14:32:00-03:00'))

/** The Monday morning of the drawings of the meeting. */
export const atMeetingDay = (page: Page) => page.clock.setFixedTime(new Date('2026-12-21T09:41:00-03:00'))
