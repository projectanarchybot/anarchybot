import { afterEach, describe, expect, it, vi } from 'vitest'
import { light } from './light'
import { oggOf, opusHead } from './ogg'
import { wavOf } from './sound'

const wav = () => new Blob([wavOf(16_000)], { type: 'audio/wav' })

/** The pages of an Ogg file: what each says of itself and the packets in it. */
function pages(file: Uint8Array) {
  const view = new DataView(file.buffer, file.byteOffset)
  const found = []
  for (let at = 0; at < file.length; ) {
    const segments = [...file.subarray(at + 27, at + 27 + file[at + 26]!)]
    const sizes: number[] = []
    let size = 0
    for (const segment of segments) {
      size += segment
      if (segment < 255) {
        sizes.push(size)
        size = 0
      }
    }
    let from = at + 27 + segments.length
    const packets = sizes.map((length) => file.slice(from, (from += length)))
    found.push({ kind: file[at + 5]!, granule: Number(view.getBigUint64(at + 6, true)), number: view.getUint32(at + 18, true), packets })
    at = from
  }
  return found
}

afterEach(() => vi.unstubAllGlobals())

describe('the Ogg file of what was said', () => {
  // A wrong end and the server hears silence after the words, or takes ten minutes for more than ten.
  it('says where the sound ends and keeps every packet whole and in order', async () => {
    const packets = Array.from({ length: 120 }, (_, at) => new Uint8Array(at === 7 ? 600 : 40).fill(at))
    const file = new Uint8Array(await oggOf(opusHead(), packets, 48_000 * 2).arrayBuffer())

    const all = pages(file)

    expect(all.map((page) => page.number)).toEqual(all.map((_, at) => at))
    expect(all[0]!.kind).toBe(2)
    expect(all.at(-1)!.kind).toBe(4)
    expect(all.at(-1)!.granule).toBe(312 + 48_000 * 2)
    expect(all.slice(2).flatMap((page) => page.packets)).toEqual(packets)
  })
})

describe('a recording on its way', () => {
  // A browser that cannot make Opus must send what it always did, and the person notice nothing.
  it('goes as it is without an encoder', async () => {
    vi.stubGlobal('AudioEncoder', undefined)
    const recording = wav()
    expect(await light(recording)).toBe(recording)
  })

  it('goes as it is when the encoder fails', async () => {
    vi.stubGlobal(
      'AudioEncoder',
      class {
        constructor() {
          throw new DOMException('no', 'NotSupportedError')
        }
      },
    )
    const recording = wav()
    expect(await light(recording)).toBe(recording)
  })
})
