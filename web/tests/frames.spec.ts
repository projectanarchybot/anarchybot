import { expect, test } from '@playwright/test'
import { atDrawingHour } from './drawingDay'
import { Server, workspace } from './imitated'

// Temporary: the pictures of before and after, to be compared. Removed before the end.
const TIMES = [0, 600, 1200, 2400, 5730, 5820, 5910]

async function frames(page: import('@playwright/test').Page, name: string) {
  for (const at of TIMES) {
    await page.evaluate((at) => {
      for (const one of document.getAnimations()) {
        one.pause()
        one.currentTime = at
      }
    }, at)
    await page.screenshot({ path: `shots/frames-${name}-${at}.png` })
  }
}

for (const theme of ['light', 'dark'] as const)
  for (const width of [1440, 390]) {
    test(`frames of the day, ${theme} ${width}`, async ({ page }) => {
      test.setTimeout(120_000)
      await atDrawingHour(page)
      await page.emulateMedia({ colorScheme: theme })
      await page.setViewportSize({ width, height: width < 500 ? 844 : 900 })
      for (const [screen, address] of [['home', '/?scene=day#/'], ['talks', '/?scene=day#/conversas']] as const) {
        await page.goto('about:blank')
        await page.goto(address)
        await expect(page.locator('.bot').first()).toBeVisible()
        await page.waitForTimeout(3000)
        await frames(page, `${screen}-${theme}-${width}`)
      }
    })

    test(`frames of every state, ${theme} ${width}`, async ({ page }) => {
      test.setTimeout(120_000)
      await page.clock.setFixedTime(new Date('2026-12-22T09:41:00-03:00'))
      await page.emulateMedia({ colorScheme: theme })
      await page.setViewportSize({ width, height: width < 500 ? 844 : 900 })
      const server = await Server.on(page)
      await page.goto('/#/conversas')
      const bot = (id: string, shape: 'arch' | 'leaf' | 'burst', color: 'orange' | 'green' | 'blue', freeSince?: number) => ({
        ...workspace.agents[0]!,
        id,
        name: id,
        shape,
        color,
        freeSince,
      })
      const now = Date.parse('2026-12-22T09:41:00-03:00')
      await server.welcome({
        ...workspace,
        agents: [
          bot('working', 'arch', 'orange'),
          bot('thinking', 'leaf', 'green'),
          bot('waiting', 'burst', 'blue'),
          bot('done', 'arch', 'blue', now - 60_000),
          bot('resting', 'leaf', 'orange'),
        ],
        conversations: [],
        live: [
          { conversationId: 'c1', activity: { agentId: 'working', state: 'working', writing: true, since: now } },
          { conversationId: 'c1', activity: { agentId: 'thinking', state: 'working', since: now } },
          { conversationId: 'c1', activity: { agentId: 'waiting', state: 'waiting', since: now, messageId: 'm', approval: { kind: 'press', target: 'x' } } },
        ],
        requests: [
          {
            conversationId: 'c1',
            projectId: 'loja',
            title: 'x',
            messageId: 'm',
            agentId: 'waiting',
            at: now,
            approval: { id: 'a', kind: 'press', target: 'x', reason: 'x', expiresAt: now + 3_600_000 },
          },
        ],
      })
      await expect(page.locator('.bot.working').first()).toBeVisible()
      await page.waitForTimeout(2000)
      await frames(page, `states-${theme}-${width}`)
    })
  }
