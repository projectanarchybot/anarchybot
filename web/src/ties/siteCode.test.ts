import { describe, expect, test } from 'vitest'
import { siteCode } from './siteCode'

describe('the code of the site', () => {
  // A name with a quote would otherwise end the attribute and write markup into the site.
  test('keeps the name of the bot inside its attributes', () => {
    const code = siteCode('https://casa.example/s/abc', 'Falar com "><script>', '"><img src=x>')
    expect(code).not.toContain('<script')
    expect(code).not.toContain('<img')
  })

  test('has no script and frames the window of the desk', () => {
    const code = siteCode('https://casa.example/s/abc', 'Talk', 'Dora')
    expect(code).toContain('src="https://casa.example/s/abc"')
    expect(code).not.toContain('<script')
  })
})
