import { describe, expect, it } from 'vitest'
import { awaySettings, keysOnlySettings } from '../lib/demo/settings'
import type { Settings } from '../lib/protocol'
import { readyToEnter } from './signIn'

const installed = (settings: Settings): Settings => ({
  ...settings,
  engines: settings.engines.map((one) => ({ ...one, installed: true })),
})

/**
 * One touch installs the program and goes on to the sign-in. Caught here: going on before the program
 * is there (the sign-in would say it is missing) or not going on after it, which asks a second touch.
 */
describe('a sign-in that waits for its program', () => {
  it('waits while the program is not there', () => {
    expect(readyToEnter(awaySettings, 'codex')).toBeUndefined()
  })

  it('goes on once it is', () => {
    expect(readyToEnter(installed(awaySettings), 'codex')?.id).toBe('codex')
  })

  it('has nothing to go on with when the account is in already, or takes keys alone, or is gone', () => {
    expect(readyToEnter(installed(awaySettings), 'claude')).toBeUndefined()
    expect(readyToEnter(installed(keysOnlySettings), 'codex')).toBeUndefined()
    expect(readyToEnter(installed(awaySettings), 'gone')).toBeUndefined()
    expect(readyToEnter(installed(awaySettings), undefined)).toBeUndefined()
  })
})
