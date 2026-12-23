import { expect, test, type Page } from '@playwright/test'
import { appBar, botList, groupList, inOrder, itemOf, lineOf, moreOf, openMore, said } from './arranged'
import { problemsOf } from './problems'

const AS_MADE = ['Lia', 'Rui', 'Ivo', 'Tobias', 'Nina', 'Dora']
const PIN = 'Fixar no topo'

async function chats(page: Page) {
  await page.goto('/?scene=day#/conversas')
  await expect(moreOf(page, 'Dora')).toBeAttached()
  return { bots: botList(page), groups: groupList(page) }
}

test('a bot is pinned under the main one and unpinned, by its button', async ({ page }) => {
  const problems = problemsOf(page)
  const { bots } = await chats(page)
  await inOrder(bots, AS_MADE)

  await openMore(page, bots, 'Tobias')
  await itemOf(page, PIN).click()
  await inOrder(bots, ['Lia', 'Tobias', 'Rui', 'Ivo', 'Nina', 'Dora'])
  await expect(lineOf(bots, 'Tobias')).toContainText('fixado')
  await said(page, 'Tobias: fixado')

  await openMore(page, bots, 'Tobias')
  await expect(itemOf(page, PIN)).toHaveCount(0)
  await itemOf(page, 'Desafixar').click()
  await expect(lineOf(bots, 'Tobias')).not.toContainText('fixado')
  await said(page, 'Tobias: desafixado')
  expect(problems).toEqual([])
})

test('the right button offers only the moves that change something', async ({ page }) => {
  const problems = problemsOf(page)
  const { bots } = await chats(page)
  await expect(moreOf(page, 'Lia')).toHaveCount(0)

  await lineOf(bots, 'Rui').click({ button: 'right' })
  await expect(itemOf(page, 'Descer')).toBeVisible()
  await expect(itemOf(page, 'Subir')).toHaveCount(0)
  await page.keyboard.press('Escape')

  await lineOf(bots, 'Dora').click({ button: 'right' })
  await expect(itemOf(page, 'Descer')).toHaveCount(0)
  await itemOf(page, 'Subir').click()
  await inOrder(bots, ['Lia', 'Rui', 'Ivo', 'Tobias', 'Dora', 'Nina'])
  await said(page, 'Dora: o quinto da lista')
  // The bot was not opened by any of it.
  await expect(page).toHaveURL(/#\/conversas$/)
  expect(problems).toEqual([])
})

test('the keyboard alone pins and moves a bot', async ({ page }) => {
  const problems = problemsOf(page)
  const { bots } = await chats(page)

  await lineOf(bots, 'Ivo').focus()
  await page.keyboard.press('Shift+F10')
  await expect(itemOf(page, PIN)).toBeFocused()
  await page.keyboard.press('Enter')
  await inOrder(bots, ['Lia', 'Ivo', 'Rui', 'Tobias', 'Nina', 'Dora'])
  await expect(moreOf(page, 'Ivo')).toBeFocused()

  await page.keyboard.press('Enter')
  await expect(itemOf(page, 'Desafixar')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(itemOf(page, 'Desafixar')).toHaveCount(0)
  expect(problems).toEqual([])
})

test('a bot is dragged to another place, among the pinned and out of them', async ({ page }) => {
  const problems = problemsOf(page)
  const { bots } = await chats(page)
  const top = { targetPosition: { x: 40, y: 6 } }

  await lineOf(bots, 'Dora').dragTo(lineOf(bots, 'Rui'), top)
  await inOrder(bots, ['Lia', 'Dora', 'Rui', 'Ivo', 'Tobias', 'Nina'])
  await expect(lineOf(bots, 'Dora')).not.toContainText('fixado')

  await openMore(page, bots, 'Tobias')
  await itemOf(page, PIN).click()
  await lineOf(bots, 'Nina').dragTo(lineOf(bots, 'Tobias'), top)
  await inOrder(bots, ['Lia', 'Nina', 'Tobias', 'Dora', 'Rui', 'Ivo'])
  await expect(lineOf(bots, 'Nina')).toContainText('fixado')

  await lineOf(bots, 'Nina').dragTo(lineOf(bots, 'Ivo'), { targetPosition: { x: 40, y: 56 } })
  await inOrder(bots, ['Lia', 'Tobias', 'Dora', 'Rui', 'Ivo', 'Nina'])
  await expect(lineOf(bots, 'Nina')).not.toContainText('fixado')
  expect(problems).toEqual([])
})

test('Escape gives up a drag', async ({ page }) => {
  const problems = problemsOf(page)
  const { bots } = await chats(page)
  const from = (await lineOf(bots, 'Dora').boundingBox())!
  const to = (await lineOf(bots, 'Rui').boundingBox())!

  await page.mouse.move(from.x + 40, from.y + 30)
  await page.mouse.down()
  await page.mouse.move(to.x + 40, to.y + 6, { steps: 8 })
  // The row in hand is where the pointer is, even over the list.
  await page.mouse.move(to.x + 40, to.y + 8)
  await expect.poll(async () => (await page.locator('[data-in-hand]').boundingBox())!.y).toBeLessThan(to.y)
  await expect(page.locator('[data-dropping]')).toHaveCount(0)
  await page.keyboard.press('Escape')
  await page.mouse.up()

  await expect(page.locator('[data-in-hand]')).toHaveCount(0)
  await inOrder(bots, AS_MADE)
  expect(problems).toEqual([])
})

test('groups are pinned in the order given, and the others keep theirs', async ({ page }) => {
  const problems = problemsOf(page)
  const { groups } = await chats(page)
  await inOrder(groups, ['Viagem para Recife', 'Casa'])

  await openMore(page, groups, 'Casa')
  await expect(itemOf(page, 'Subir')).toHaveCount(0)
  await itemOf(page, PIN).click()
  await inOrder(groups, ['Casa', 'Viagem para Recife'])
  await expect(lineOf(groups, 'Casa')).toContainText('fixado')

  await lineOf(groups, 'Viagem').dragTo(lineOf(groups, 'Casa'), { targetPosition: { x: 40, y: 6 } })
  await inOrder(groups, ['Viagem para Recife', 'Casa'])
  await expect(lineOf(groups, 'Viagem')).toContainText('fixado')

  await openMore(page, groups, 'Viagem')
  await itemOf(page, 'Descer').click()
  await inOrder(groups, ['Casa', 'Viagem para Recife'])
  expect(problems).toEqual([])
})

test('the apps of the menu are moved, between home and the page of apps', async ({ page }) => {
  const problems = problemsOf(page)
  await chats(page)
  const bar = appBar(page)
  const app = (name: string) => bar.getByRole('link', { name, exact: true })
  await expect(bar.locator('li[data-arrange] [popover]').first()).toBeAttached()

  await app('Rotinas').click({ button: 'right' })
  await expect(itemOf(page, PIN)).toHaveCount(0)
  await itemOf(page, 'Subir').click()
  await expect(bar.locator('li > a')).toContainText(['Conversas', 'Rotinas', 'Quadro', 'Automações'])

  await app('Fluxos').dragTo(app('Conversas'), { targetPosition: { x: 30, y: 6 } })
  await expect(bar.locator('li > a')).toContainText(['Fluxos', 'Conversas', 'Rotinas', 'Quadro'])
  await expect(bar.locator('li > a').last()).toHaveText('Apps')
  await expect(bar.locator(':scope > ul').first().locator(':scope > li:not([data-arrange])')).toHaveCount(2)

  // Taking an app out and putting it back leaves the others where they were put.
  await page.evaluate(() => (location.hash = '#/apps'))
  await page.getByRole('button', { name: 'Arrumar o menu' }).click()
  await page.getByRole('button', { name: 'Tirar Quadro do menu' }).click()
  await expect(app('Quadro')).toHaveCount(0)
  await expect(bar.locator('li > a')).toContainText(['Fluxos', 'Conversas', 'Rotinas', 'Automações'])
  expect(problems).toEqual([])
})

test.describe('with a finger', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true })

  /** A finger on the line of a bot, which moves `by` and stays long enough to be holding. */
  async function touch(page: Page, name: string, by: number) {
    const box = (await lineOf(botList(page), name).boundingBox())!
    const session = await page.context().newCDPSession(page)
    const at = (y: number) => [{ x: box.x + 80, y }]
    const middle = box.y + box.height / 2
    await session.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: at(middle) })
    for (let moved = 10; moved <= by; moved += 10) {
      await session.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: at(middle - moved) })
    }
    await page.waitForTimeout(700)
    await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
  }

  test('holding a bot opens what can be done with it, and lifting does not open the bot', async ({ page }) => {
    const problems = problemsOf(page)
    const { bots } = await chats(page)
    await touch(page, 'Tobias', 0)
    await expect(itemOf(page, PIN)).toBeVisible()
    await expect(page).toHaveURL(/#\/conversas$/)
    await itemOf(page, PIN).tap()
    await inOrder(bots, ['Lia', 'Tobias', 'Rui', 'Ivo', 'Nina', 'Dora'])
    expect(problems).toEqual([])
  })

  test('scrolling the list opens nothing', async ({ page }) => {
    const problems = problemsOf(page)
    await chats(page)
    await touch(page, 'Nina', 120)
    await expect(itemOf(page, PIN)).toHaveCount(0)
    await expect(page).toHaveURL(/#\/conversas$/)
    expect(problems).toEqual([])
  })
})
