/** The demo as a person of the simple mode sees it. */

import type { Page } from '@playwright/test'
import { atDrawingHour } from './drawingDay'

export const turnSimple = async (page: Page, more = '') => {
  await atDrawingHour(page)
  await page.goto(`/?scene=still${more}#/configuracoes/aparencia`)
  await page.getByRole('switch', { name: 'Modo avançado' }).uncheck()
}

/** Goes there without loading the demo again, which would forget the mode. */
export const at = (page: Page, hash: string) => page.evaluate((next) => (location.hash = next), hash)
