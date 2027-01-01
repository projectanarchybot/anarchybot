import { expect, test, type Page } from '@playwright/test'
import { openConversation, type Server } from './imitated'

const REQUESTS = ['o que tenho na agenda hoje', 'quanto gastei nesta semana', 'me conta as notícias do dia']
const chips = (page: Page) => page.getByRole('button', { name: /^Usar a sugestão/ })

/** A greeting of the person and the answer to it, in the conversation that is open. */
function greeted(server: Server): void {
  server.tell({
    type: 'conversation',
    conversation: {
      id: 'c1',
      title: 'Carrinho vazio',
      agentIds: ['nina'],
      messages: [
        { id: 'oi', at: Date.now(), text: 'bom dia' },
        { id: 'ola', agentId: 'nina', at: Date.now(), text: 'Bom dia! Em que ajudo?' },
      ],
      hasOlder: false,
      activities: [],
    },
  })
}

// A button that only wrote in the field, or stayed after being used, would cost a second touch or
// send the same thing twice.
test('after only a greeting, one touch sends what is usually asked', async ({ page }) => {
  const server = await openConversation(page)
  greeted(server)
  await server.reply('usual', { usual: REQUESTS })
  await expect(chips(page)).toHaveCount(3)
  // By its own address, so that a phone shows the conversation and not the list.
  await page.evaluate(() => (location.hash = '#/conversa/c1'))

  for (const scheme of ['light', 'dark'] as const) {
    for (const [size, viewport] of [['wide', { width: 1280, height: 800 }], ['phone', { width: 390, height: 780 }]] as const) {
      await page.emulateMedia({ colorScheme: scheme })
      await page.setViewportSize(viewport)
      await expect(chips(page).last()).toBeInViewport()
      await page.screenshot({ path: `shots/usual-${size}-${scheme}.png` })
    }
  }

  await chips(page).nth(1).click()

  expect((await server.next('send')).message.text).toBe(REQUESTS[1])
  await expect(chips(page)).toHaveCount(0)
})

// A server with nothing to offer must leave the conversation as it was.
test('with nothing usual, what the answer suggests is still there', async ({ page }) => {
  const server = await openConversation(page)
  server.tell({
    type: 'conversation',
    conversation: {
      id: 'c1',
      title: 'Carrinho vazio',
      agentIds: ['nina'],
      messages: [
        { id: 'oi', at: Date.now(), text: 'oi' },
        { id: 'ola', agentId: 'nina', at: Date.now(), text: 'Oi!', next: 'Ver a agenda' },
      ],
      hasOlder: false,
      activities: [],
    },
  })
  await server.reply('usual', { usual: [] })

  await expect(chips(page)).toHaveAccessibleName('Usar a sugestão: Ver a agenda')
})
