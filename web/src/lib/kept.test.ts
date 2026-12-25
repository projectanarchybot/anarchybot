import { afterEach, expect, it, vi } from 'vitest'
import { ConversationView } from './conversation.svelte'
import { bringBack, forgetAll, rest } from './kept'

const KEY = 'anarchy.draft.c'

/** As a browser has it: its keys are what is kept. */
function browser(): Record<string, string> {
  const kept: Record<string, string> = {}
  Object.defineProperties(kept, {
    getItem: { value: (key: string) => kept[key] ?? null },
    setItem: { value: (key: string, value: string) => (kept[key] = value) },
    removeItem: { value: (key: string) => delete kept[key] },
  })
  vi.stubGlobal('localStorage', kept)
  vi.useFakeTimers()
  return kept
}

const opened = () => new ConversationView({ id: 'c', title: 'Casa', agentIds: [], messages: [], hasOlder: false, activities: [] })

afterEach(() => {
  forgetAll()
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

it('does not write down again what was only shown, though another tab sent it before the field was there', () => {
  const kept = browser()
  kept[KEY] = JSON.stringify({ by: 'bia', at: 1, text: 'ainda escrevendo' })
  const view = opened()
  bringBack(view, 'bia', true)
  expect(view.draft).toBe('ainda escrevendo')

  delete kept[KEY]
  rest(view, 'bia')
  vi.runAllTimers()
  expect(kept[KEY]).toBeUndefined()

  view.draft = 'ainda escrevendo mais'
  rest(view, 'bia')
  vi.runAllTimers()
  expect(JSON.parse(kept[KEY]!)).toMatchObject({ by: 'bia', text: 'ainda escrevendo mais' })
})

it('writes down a text begun again after it was sent', () => {
  const kept = browser()
  const view = opened()
  for (const text of ['oi', '', 'oi']) {
    view.draft = text
    rest(view, 'bia')
    vi.runAllTimers()
    expect(Object.hasOwn(kept, KEY)).toBe(text !== '')
  }
})
