/** The lists a person puts in order, as the screen tests find and read them. */
import { expect, type Locator, type Page } from '@playwright/test'

export const contacts = (page: Page) => page.getByRole('navigation', { name: 'Conversas' })
export const botList = (page: Page) => contacts(page).getByRole('list', { name: 'Seus bots' })
export const groupList = (page: Page) => contacts(page).getByRole('list', { name: 'Canais' })
/** A bot in the list of the page of bots: the menu beside names them all too, with other addresses. */
export const botCard = (page: Page, name: string | RegExp) => page.locator('a[href^="#/agentes/"]').filter({ hasText: name })
export const appBar = (page: Page) => page.getByRole('navigation', { name: 'Seções' })
/** The apps of the menu, once what moves them came. */
export async function movableApps(page: Page) {
  const bar = appBar(page)
  await expect(bar.locator('li[data-arrange] [popover]').first()).toBeAttached()
  return { bar, app: (name: string) => bar.getByRole('link', { name, exact: true }) }
}
/** Opens with the menu as this device would have it: folded into the bar of apps, or open. */
const menuKept = (folded: 'yes' | 'no') => (page: Page) => page.addInitScript((kept) => localStorage.setItem('folded', kept), folded)
export const folded = menuKept('yes')
export const unfolded = menuKept('no')

export const lineOf = (list: Locator, name: string) => list.getByRole('link', { name: new RegExp(`^${name}`) })
export const moreOf = (page: Page, name: string) => page.getByRole('button', { name: `Opções de ${name}` })
export const itemOf = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
export const said = (page: Page, text: string) => expect(page.getByRole('status').filter({ hasText: text })).toHaveCount(1)

/** The names of the lines, from the top. */
export const inOrder = (list: Locator, names: string[]) => expect(list.locator('li > a span.text-15')).toHaveText(names)

/** Opens what can be done with a line by its button, which comes with the pointer over the line. */
export async function openMore(page: Page, list: Locator, name: string): Promise<void> {
  await lineOf(list, name).hover()
  await moreOf(page, name).click()
}

/** A phone, held in the hand. */
export const FINGER = { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true }

/** A finger put down `in` px from the left of a line, moved by `x` and `y` in small steps, held `stay` ms and lifted. */
export async function drag(page: Page, line: Locator, { x = 0, y = 0, stay = 0, from = 80 }): Promise<void> {
  // The bots come after the channels, which may put one below the screen.
  await line.scrollIntoViewIfNeeded()
  const box = (await line.boundingBox())!
  const session = await page.context().newCDPSession(page)
  const middle = box.y + box.height / 2
  const at = (part: number) => [{ x: box.x + from + x * part, y: middle + y * part }]
  const steps = Math.floor(Math.max(Math.abs(x), Math.abs(y)) / 10)
  await session.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: at(0) })
  for (let step = 1; step <= steps; step++) {
    await session.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: at(step / steps) })
  }
  if (stay > 0) await page.waitForTimeout(stay)
  await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
}

/** A finger on a line, which moves up `by` and stays long enough to be holding. */
export const touch = (page: Page, line: Locator, by = 0): Promise<void> => drag(page, line, { y: -by, stay: 700 })
