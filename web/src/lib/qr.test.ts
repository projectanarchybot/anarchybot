import { execFileSync } from 'node:child_process'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { afterAll, describe, expect, it } from 'vitest'
import { modules } from './qr'

const folder = mkdtempSync(join(tmpdir(), 'qr-'))
afterAll(() => rmSync(folder, { recursive: true }))

/** What a reader of QR codes finds in the drawing of `text`, at 4 pixels a module and a margin of 4. */
function read(text: string): string {
  const { size, dark } = modules(text)
  const side = (size + 8) * 4
  const pixels = Uint8Array.from({ length: side * side }, (_, at) => {
    const x = Math.floor((at % side) / 4) - 4
    const y = Math.floor(at / side / 4) - 4
    return x >= 0 && x < size && y >= 0 && y < size && dark[y * size + x] ? 0 : 255
  })
  const file = join(folder, 'code.pgm')
  writeFileSync(file, Buffer.concat([Buffer.from(`P5\n${side} ${side}\n255\n`), pixels]))
  return execFileSync('zbarimg', ['--quiet', '--raw', file], { encoding: 'utf8' }).replace(/\n$/, '')
}

describe('a QR code is read back', () => {
  // One for each way the words are split, and the longest.
  it.each([1, 14, 30, 60, 84, 100, 120, 150, 178, 211, 250, 287, 330, 362, 412])('%i bytes', (length) => {
    const text = 'https://casa.rede-exemplo.ts.net/enter?pair='.repeat(10).slice(0, length)
    expect(read(text)).toBe(text)
  })

  it('refuses what does not fit', () => {
    expect(() => modules('x'.repeat(500))).toThrow()
  })
})
