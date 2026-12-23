import { expect, type Page } from '@playwright/test'
import type { Conversation, Message, Topic } from '../src/lib/protocol'
import type { Server } from './imitated'

const DAY = 24 * 60 * 60 * 1000

export const HOTEL = 'Vocês escolheram o Hotel da Aurora. Falta o traslado e o passeio de Olinda.'
const BEGINNING = 'O melhor é ir de ônibus até o centro e a pé dali. Leva 40 minutos e custa R$ 9.'

/** Seventy paragraphs: well past two screens. */
export const TALL = [BEGINNING, ...Array.from({ length: 70 }, (_, i) => `Trecho ${i + 1} do caminho.`)].join('\n\n')

export const said = (id: string, text: string, at: number, agentId?: string): Message => ({ id, text, at, agentId })

/** A conversation left six days ago, with a tall answer that is no longer the newest. */
export function trip(now = Date.now(), extra: Partial<Conversation> = {}): Conversation {
  const then = now - 6 * DAY
  return {
    id: 'c1',
    title: 'Carrinho vazio',
    agentIds: ['nina'],
    messages: [
      said('q1', 'Como chego ao centro?', then - 3000),
      said('a1', TALL, then - 2000, 'nina'),
      said('q2', 'E o hotel?', then - 1000),
      said('a2', 'Fica o da Aurora.', then, 'nina'),
    ],
    hasOlder: false,
    activities: [],
    recap: { text: HOTEL, at: then, after: 'a2' },
    ...extra,
  }
}

export const topics = (now = Date.now()): Topic[] => [
  { messageId: 'q2', at: now, text: 'Escolha do hotel' },
  { messageId: 'q1', at: now - 7 * DAY, text: 'Passagens' },
]

/** Answers the tab that opens the conversation. */
export async function showTrip(server: Server, page: Page, conversation: Conversation): Promise<void> {
  await server.next('open')
  server.tell({ type: 'conversation', conversation })
  await expect(page.locator('article').first()).toBeAttached()
}

/** From the menu of the conversation to the list, answered. */
export async function jumpList(server: Server, page: Page): Promise<void> {
  await page.getByRole('button', { name: 'Mais opções' }).press('Enter')
  await page.getByRole('button', { name: 'Pular na conversa' }).press('Enter')
  await server.reply('topics', { topics: topics() })
  await expect(page.getByRole('button', { name: /Escolha do hotel/ })).toBeFocused()
}
