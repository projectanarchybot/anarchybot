// What is said where the page once told the person to install a browser.
import { beforeAll, describe, expect, it } from 'vitest'
import { browserSaid } from './browserSaid'
import { speakPages } from './page-texts'
import type { OwnBrowser, Workspace } from './protocol'

const withOwn = (ownBrowser?: OwnBrowser): Workspace => ({ projects: [], models: { claude: [], codex: [] }, agents: [], conversations: [], requests: [], live: [], browser: true, ownBrowser })

beforeAll(speakPages)

describe('the browser of the bots', () => {
  it('says nothing of one that is there', () => expect(browserSaid(withOwn())).toBeUndefined())

  it('says how much of the download has come', () => {
    expect(browserSaid(withOwn({ state: 'coming', done: 50, total: 200 }))).toEqual({ text: 'Downloading the browser: 25%', missing: false })
    expect(browserSaid(withOwn({ state: 'coming', done: 50 }))?.text).toBe('Downloading the browser')
  })

  it('gives a button to whatever the person can do something about', () => {
    expect(browserSaid(withOwn({ state: 'failed', failed: 'disk' }))).toMatchObject({ missing: true, button: 'Try again' })
    expect(browserSaid(withOwn({ state: 'lacks', fixable: true }))).toMatchObject({ missing: true, button: 'Install' })
    expect(browserSaid(withOwn({ state: 'toCome' }))?.button).toBeUndefined()
  })

  it('never asks the person to install one', () => {
    const none = browserSaid({ ...withOwn(), browser: undefined })
    expect(none).toMatchObject({ missing: true })
    expect(none?.text).not.toMatch(/chrome|edge/i)
  })
})
