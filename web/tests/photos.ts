/** The pictures of a screen: computer and phone, light and dark, each one without a fault. */

import { expect, test, type Page } from '@playwright/test'
import { faultless, problemsOf } from './problems'

const SIZES = [['computer', 1440, 900], ['phone', 390, 844]] as const

export function photographed(what: string, shot: string, open: (page: Page) => Promise<void>) {
  for (const [where, width, height] of SIZES)
    for (const scheme of ['light', 'dark'] as const)
      test(`${what}, ${where} ${scheme}`, async ({ page }) => {
        const problems = problemsOf(page)
        await page.setViewportSize({ width, height })
        await page.emulateMedia({ colorScheme: scheme })
        await open(page)
        await page.evaluate(() => document.fonts.ready)
        await expect(page.locator('#opening')).toHaveCount(0)
        await page.screenshot({ path: `shots/${shot}-${where}-${scheme}.png` })
        await faultless(page, problems)
      })
}
