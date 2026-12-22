import AxeBuilder from '@axe-core/playwright'
import { expect, test, type Page } from '@playwright/test'

const phone = { width: 390, height: 844 }
const tablet = { width: 1024, height: 768 }

type Screen = { name: string; path: string; size?: { width: number; height: number }; prepare?: (page: Page) => Promise<void> }

const openChanges = async (page: Page) => {
  await page.getByRole('button', { name: /Ver código|^Mudanças/ }).click()
  await expect(page.getByRole('dialog')).toBeVisible()
}

const screens: Screen[] = [
  { name: 'conversa', path: '/?scene=still' },
  { name: 'estados', path: '/?scene=states' },
  { name: 'sem-conexao', path: '/?scene=offline' },
  { name: 'mudancas', path: '/?scene=still', prepare: openChanges },
  { name: 'nova', path: '/?scene=still#/nova' },
  { name: 'resposta-longa', path: '/?scene=still#/conversa/agenda' },
  { name: 'tablet-conversa', path: '/?scene=still', size: tablet },
  { name: 'celular-inicio', path: '/?scene=still', size: phone },
  { name: 'celular-conversa', path: '/?scene=still#/conversa/pix', size: phone },
  { name: 'celular-mudancas', path: '/?scene=still#/conversa/pix', size: phone, prepare: openChanges },
  { name: 'celular-nova', path: '/?scene=still#/nova', size: phone },
]

for (const theme of ['light', 'dark'] as const) {
  for (const screen of screens) {
    test(`${screen.name}, ${theme}`, async ({ page }) => {
      const problems: string[] = []
      page.on('console', (message) => message.type() === 'error' && problems.push(message.text()))
      page.on('pageerror', (error) => problems.push(error.message))

      await page.emulateMedia({ colorScheme: theme, reducedMotion: 'reduce' })
      if (screen.size) await page.setViewportSize(screen.size)
      await page.goto(screen.path)
      await expect(page.getByRole('main')).toBeVisible()
      await screen.prepare?.(page)
      await page.evaluate(() => document.fonts.ready)
      await page.screenshot({ path: `shots/${screen.name}-${theme}.png` })

      const { violations } = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa']).analyze()
      expect(violations.map((one) => `${one.id}: ${one.nodes.map((node) => `${node.html} ${node.failureSummary}`).join('\n')}`)).toEqual([])
      expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth), 'nothing overflows sideways').toBeLessThanOrEqual(0)
      expect(problems).toEqual([])
    })
  }
}
