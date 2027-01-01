import { describe, expect, it } from 'vitest'
import { Listing } from './listing'
import type { ConversationSummary, Workspace } from './protocol'

const one = (id: string, updatedAt: number, title = id): ConversationSummary => ({ id, title, agentIds: [], latest: '', updatedAt })
const workspace = (conversations: ConversationSummary[], rest?: number, cut?: number) =>
  ({ project: { id: 'p', name: 'p', path: '' }, conversations, ...(rest !== undefined && { rest, cut }) }) as Workspace
const ids = (of: Workspace) => of.conversations.map((each) => each.id)

describe('a long list that comes in parts', () => {
  // A part put in the wrong place, or told twice, would show as a list out of order.
  it('is put together in the order of the latest', () => {
    const listing = new Listing()
    const head = listing.workspace(workspace([one('a', 9), one('b', 8), one('old-pinned', 1)], 2, 8))

    expect(head.ask).toBe(true)
    const part = listing.listed([one('c', 5)], 1)!
    expect(part.ask).toBe(true)
    const last = listing.listed([one('d', 3)], 0)!

    expect(last.ask).toBe(false)
    expect(ids(last.workspace)).toEqual(['a', 'b', 'c', 'd', 'old-pinned'])
  })

  // A change while the rest comes must neither empty the list nor ask twice.
  it('keeps what was told when the top of it changes', () => {
    const listing = new Listing()
    listing.workspace(workspace([one('a', 9)], 2, 9))
    listing.listed([one('c', 5)], 1)

    const changed = listing.workspace(workspace([one('a', 10, 'renamed')], 2, 10))

    expect(changed.ask).toBe(false)
    expect(ids(changed.workspace)).toEqual(['a', 'c'])
    expect(changed.workspace.conversations[0]!.title).toBe('renamed')
  })

  // After a fall the list on the screen stays, and what was removed meanwhile leaves at the end.
  it('comes back after a fall without losing or keeping too much', () => {
    const listing = new Listing()
    listing.workspace(workspace([one('a', 9), one('gone', 5), one('c', 3)]))
    listing.again()

    const head = listing.workspace(workspace([one('a', 9)], 1, 9))

    expect(head.ask).toBe(true)
    expect(ids(head.workspace)).toEqual(['a', 'gone', 'c'])
    expect(ids(listing.listed([one('c', 3)], 0)!.workspace)).toEqual(['a', 'c'])
  })

  // A server from before, and a short list, send all of it.
  it('takes a whole list as it is', () => {
    const listing = new Listing()
    const whole = workspace([one('a', 9)])

    expect(listing.workspace(whole)).toEqual({ workspace: whole, ask: false })
    expect(listing.listed([one('b', 1)], 0)).toBeUndefined()
  })
})
