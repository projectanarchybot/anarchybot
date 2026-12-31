import { describe, expect, test } from 'vitest'
import { siteCode } from './siteCode'

describe('the code of the site', () => {
  // A name with a quote would otherwise end the attribute and write markup into the site.
  test('keeps the name of the bot inside its attributes', () => {
    const code = siteCode('https://casa.example/s/abc', 'Falar com "><script>', '"><img src=x>', '"><b>')
    expect(code).not.toContain('<script')
    expect(code).not.toContain('<img')
    expect(code).not.toContain('<b>')
  })

  test('has no script and frames the window of the desk', () => {
    const code = siteCode('https://casa.example/s/abc', 'Talk', 'Dora', 'Close')
    expect(code).toContain('src="https://casa.example/s/abc"')
    expect(code).toContain('aria-label="Close"')
    expect(code).not.toContain('<script')
  })

  // With one name for all, the button of one bot would open the window of another on the same page.
  test('names the window of each bot apart', () => {
    const named = (address: string) => /popovertarget="([^"]+)"/.exec(siteCode(address, 'Talk', 'Dora', 'Close'))?.[1]
    expect(named('https://casa.example/s/abc')).not.toBe(named('https://casa.example/s/def'))
  })
})
