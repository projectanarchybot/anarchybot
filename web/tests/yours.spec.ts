import { expect, test, type Page } from '@playwright/test'
import { emptySettings } from '../src/lib/demo/settings'
import type { Entry, Workspace } from '../src/lib/protocol'
import { Server, workspace } from './imitated'
import { dialog, press } from './named'
import { faultless, problemsOf } from './problems'

// What a person has of their own: the record of who entered, the account they erase and the sound
// of what they recorded.

/** A member of the house, who sees the card of their account. */
const house: Workspace = { ...workspace, me: { id: 'bia', role: 'member' }, people: [{ id: 'bia', name: 'Bia' }, { id: 'marina', name: 'Marina' }] }

const AT = Date.UTC(2027, 0, 7, 11, 12)
const line = (id: number, more: Partial<Entry>): Entry => ({ id, at: AT, personId: 'bia', kind: 'entered', device: 'Chrome · Android', place: 'away', times: 1, open: false, ...more })
const entries: Entry[] = [
  line(4, { open: true }),
  line(3, { kind: 'codeChanged', personId: 'marina', device: '', place: '' }),
  line(2, { kind: 'role', by: 'marina', device: '', place: '' }),
  line(1, { kind: 'wrongCode', times: 3, place: 'home' }),
]

async function openSettings(page: Page, part: 'acesso' | 'antigas' | 'backup' | 'perfil'): Promise<Server> {
  const server = await Server.on(page)
  await page.goto(`/#/configuracoes/${part}`)
  await server.welcome(house)
  await server.reply('settings', { settings: emptySettings })
  return server
}

test('the record says who entered, and who it was not is sent away', async ({ page }) => {
  const server = await openSettings(page, 'acesso')
  await server.reply('entries', { entries })
  await expect(page.getByText('3 tentativas de acesso incorretas')).toBeVisible()
  await expect(page.getByText('Marina trocou o link de acesso')).toBeVisible()

  await page.getByRole('button', { name: /^Você entrou/ }).click()
  await expect(dialog(page, 'Não foi você?')).toBeVisible()
  await press(page, 'Não fui eu')
  expect(await server.reply('disownEntry', { entries: entries.slice(1) })).toMatchObject({ id: 4 })
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(page.getByRole('button', { name: /^Você entrou/ })).toHaveCount(0)
})

test('an account asked to be erased says the day and can be kept', async ({ page }) => {
  const server = await openSettings(page, 'perfil')
  await server.reply('ownData', { ownData: {} })
  await press(page, 'Apagar a conta')
  await expect(dialog(page, 'Apagar a sua conta?')).toBeVisible()
  await press(page, 'Cancelar')

  await page.getByRole('button', { name: 'Apagar a conta' }).click()
  await dialog(page, 'Apagar a sua conta?').getByRole('button', { name: 'Apagar a conta' }).click()
  await server.reply('eraseAccount', { ownData: { leavesAt: AT } })
  await expect(page.getByText('Sua conta será apagada em 7 de janeiro')).toBeVisible()

  await press(page, 'Manter a conta')
  await server.reply('stay', { ownData: {} })
  await expect(page.getByRole('button', { name: 'Apagar a conta' })).toBeVisible()
})

/**
 * A member has no group of the backup, so on a computer the whole page is there: the card of old
 * conversations asks first how the account stands, and the card of the account asks it again. A
 * phone shows the old conversations alone.
 */
async function answerSound(page: Page, server: Server, audioDays?: number): Promise<void> {
  await server.reply('leaving', { leaving: { conversations: [] } })
  await server.reply('ownData', { ownData: { audioDays } })
  if (page.viewportSize()!.width > 390) await server.reply('ownData', { ownData: { audioDays } })
}

test('old recordings are kept until the person turns it on', async ({ page }) => {
  const server = await openSettings(page, 'antigas')
  await answerSound(page, server)
  const on = page.getByRole('switch', { name: 'Apagar áudios antigos' })
  await expect(on).not.toBeChecked()

  await on.click()
  expect(await server.reply('setAudioDays', { ownData: { audioDays: 90 } })).toMatchObject({ days: 90 })
  await expect(on).toBeChecked()
})

for (const theme of ['light', 'dark'] as const) {
  for (const [width, height] of [[1440, 900], [390, 844]] as const) {
    test(`as drawn: what is yours, ${width}, ${theme}`, async ({ page }) => {
      const problems = problemsOf(page)
      await page.emulateMedia({ colorScheme: theme, reducedMotion: 'reduce' })
      await page.setViewportSize({ width, height })
      const shot = (name: string) => page.screenshot({ path: `shots/${name}-${width}-${theme}.png`, fullPage: true })

      const server = await openSettings(page, 'acesso')
      await server.reply('entries', { entries })
      // The logo of the opening is over the screen until it gives place to it.
      await expect(page.locator('#opening')).toHaveCount(0)
      const record = page.getByRole('heading', { name: 'Registro' })
      await record.scrollIntoViewIfNeeded()
      await shot('f549')
      await page.evaluate(() => (location.hash = '#/configuracoes/perfil'))
      await server.reply('ownData', { ownData: {} })
      await page.getByRole('button', { name: 'Baixar meus dados' }).scrollIntoViewIfNeeded()
      await shot('f419')
      await faultless(page, problems)
    })

    test(`as drawn: old recordings, ${width}, ${theme}`, async ({ page }) => {
      const problems = problemsOf(page)
      await page.emulateMedia({ colorScheme: theme, reducedMotion: 'reduce' })
      await page.setViewportSize({ width, height })
      const server = await openSettings(page, 'antigas')
      await answerSound(page, server, 90)
      await expect(page.locator('#opening')).toHaveCount(0)
      await page.getByRole('switch', { name: 'Apagar áudios antigos' }).scrollIntoViewIfNeeded()
      await page.screenshot({ path: `shots/f552-${width}-${theme}.png`, fullPage: true })
      await faultless(page, problems)
    })
  }
}
