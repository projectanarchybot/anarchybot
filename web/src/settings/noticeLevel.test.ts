import { describe, expect, it } from 'vitest'
import type { NoticeKinds, Notices } from '../lib/protocol'
import { choicesFor, levelOf } from './noticeLevel'

const every = (requests: boolean, answers: boolean, routines: boolean, limit: boolean, reminders: boolean): NoticeKinds => ({ requests, answers, routines, limit, reminders })
const all = every(true, true, true, true, true)
const mine = every(true, false, false, false, true)
const nothing = every(false, false, false, false, false)
const bot = { name: 'team_bot', tied: true }

const notices = (kinds: Partial<Notices>): Notices => ({ push: all, telegram: all, whatsapp: all, slack: all, discord: all, ...kinds }) as Notices

describe('the level of the notices', () => {
  // Catches a level said for choices that are not it, which would then be lost by choosing nothing.
  it('is read from what every channel the person has is told', () => {
    expect(levelOf(notices({}))).toBe('all')
    expect(levelOf(notices({ push: mine, telegram: mine, bot }))).toBe('mine')
    expect(levelOf(notices({ push: nothing }))).toBe('none')
  })

  it('is custom where the channels differ or match none of the three', () => {
    expect(levelOf(notices({ telegram: mine, bot }))).toBe('custom')
    expect(levelOf(notices({ push: every(true, true, false, true, true) }))).toBe('custom')
  })

  // Catches a channel that is not connected making a person who never chose anything "custom".
  it('ignores a channel that is not there', () => {
    expect(levelOf(notices({ telegram: mine }))).toBe('all')
  })

  it('is chosen for every channel at once, connected or not', () => {
    expect(choicesFor('mine').map(({ way, kinds }) => [way, kinds])).toEqual([
      ['push', mine],
      ['telegram', mine],
      ['whatsapp', mine],
      ['slack', mine],
      ['discord', mine],
    ])
  })
})
