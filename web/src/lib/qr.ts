/**
 * QR codes (ISO/IEC 18004), for the links the screen shows to a camera: bytes, correction level M,
 * versions 1 to 15, which is room for more than 400 bytes.
 */

/** Of each version: the correction words of each block, and how many blocks. */
const BLOCKS: readonly (readonly [number, number])[] = [
  [10, 1], [16, 1], [26, 1], [18, 2], [24, 2], [16, 4], [18, 4], [22, 4],
  [22, 5], [26, 5], [30, 5], [22, 8], [22, 9], [24, 9], [24, 10],
]

/** Powers of 2 in the field of 256 elements with the polynomial 0x11D, and their inverse. */
const EXP = new Uint8Array(510)
const LOG = new Uint8Array(256)
for (let power = 0, value = 1; power < 255; power++) {
  EXP[power] = EXP[power + 255] = value
  LOG[value] = power
  value = (value << 1) ^ (value & 0x80 ? 0x11d : 0)
}

const times = (a: number, b: number): number => (a && b ? EXP[LOG[a]! + LOG[b]!]! : 0)

/** The words that let a damaged block be read: the remainder of Reed and Solomon. */
function correction(block: Uint8Array, count: number): Uint8Array {
  const divisor = new Uint8Array(count)
  divisor[count - 1] = 1
  for (let root = 0; root < count; root++) {
    for (let at = 0; at < count; at++) divisor[at] = times(divisor[at]!, EXP[root]!) ^ (divisor[at + 1] ?? 0)
  }
  const remainder = new Uint8Array(count)
  for (const byte of block) {
    const factor = byte ^ remainder[0]!
    remainder.copyWithin(0, 1)
    remainder[count - 1] = 0
    for (let at = 0; at < count; at++) remainder[at]! ^= times(divisor[at]!, factor)
  }
  return remainder
}

/** The words of a version, data and correction together, from the modules left for them. */
function capacity(version: number): number {
  let modules = (16 * version + 128) * version + 64
  if (version >= 2) {
    const aligned = Math.floor(version / 7) + 2
    modules -= (25 * aligned - 10) * aligned - 55
  }
  if (version >= 7) modules -= 36
  return Math.floor(modules / 8)
}

/** The data as the words of its version, with correction, in the order they are placed. */
function encode(bytes: Uint8Array): { version: number; words: number[] } {
  let version = 0
  let room = 0
  let lengthBits = 8
  do {
    const block = BLOCKS[version++]
    if (!block) throw new Error('too long for a QR code')
    room = capacity(version) - block[0] * block[1]
    lengthBits = version < 10 ? 8 : 16
  } while (4 + lengthBits + bytes.length * 8 > room * 8)

  const bits: number[] = []
  const push = (value: number, count: number) => {
    for (let at = count - 1; at >= 0; at--) bits.push((value >> at) & 1)
  }
  push(0b0100, 4)
  push(bytes.length, lengthBits)
  for (const byte of bytes) push(byte, 8)
  push(0, Math.min(4, room * 8 - bits.length))
  push(0, (8 - (bits.length % 8)) % 8)
  for (let pad = 0xec; bits.length < room * 8; pad ^= 0xec ^ 0x11) push(pad, 8)
  const data = Uint8Array.from({ length: room }, (_, at) => bits.slice(at * 8, at * 8 + 8).reduce((byte, bit) => byte * 2 + bit, 0))

  const [perBlock, count] = BLOCKS[version - 1]!
  let taken = 0
  const blocks = Array.from({ length: count }, (_, at) => {
    // The last blocks take one word more, when they do not divide evenly.
    const length = Math.floor(room / count) + (at >= count - (room % count) ? 1 : 0)
    const block = data.subarray(taken, (taken += length))
    return { block, check: correction(block, perBlock) }
  })
  const words: number[] = []
  const longest = Math.ceil(room / count)
  for (let at = 0; at < longest; at++) {
    for (const { block } of blocks) if (at < block.length) words.push(block[at]!)
  }
  for (let at = 0; at < perBlock; at++) for (const { check } of blocks) words.push(check[at]!)
  return { version, words }
}

/** A value followed by the remainder of it divided by `generator`, which lets it be checked. */
function checked(value: number, generator: number, degree: number): number {
  let remainder = value
  for (let at = 0; at < degree; at++) remainder = (remainder << 1) ^ ((remainder >> (degree - 1)) * generator)
  return (value << degree) | remainder
}

/** Where each of the eight masks flips a module. */
const MASKS: readonly ((x: number, y: number) => boolean)[] = [
  (x, y) => (x + y) % 2 === 0,
  (_, y) => y % 2 === 0,
  (x) => x % 3 === 0,
  (x, y) => (x + y) % 3 === 0,
  (x, y) => (Math.floor(x / 3) + Math.floor(y / 2)) % 2 === 0,
  (x, y) => ((x * y) % 2) + ((x * y) % 3) === 0,
  (x, y) => (((x * y) % 2) + ((x * y) % 3)) % 2 === 0,
  (x, y) => (((x + y) % 2) + ((x * y) % 3)) % 2 === 0,
]

/** How hard a drawing is for a camera: long runs, blocks, what looks like a corner, and unevenness. */
function penalty(dark: Uint8Array, size: number): number {
  let score = 0
  const lines = Array.from({ length: size * 2 }, (_, line) =>
    Array.from({ length: size }, (_, at) => dark[line < size ? line * size + at : at * size + line - size]).join(''),
  )
  for (const line of lines) {
    for (const [run] of line.matchAll(/0{5,}|1{5,}/g)) score += run.length - 2
    score += 40 * (line.match(/(?=10111010000|00001011101)/g)?.length ?? 0)
  }
  for (let y = 0; y < size - 1; y++) {
    for (let x = 0; x < size - 1; x++) {
      const at = y * size + x
      const sum = dark[at]! + dark[at + 1]! + dark[at + size]! + dark[at + size + 1]!
      if (sum === 0 || sum === 4) score += 3
    }
  }
  const share = dark.reduce((total, one) => total + one, 0) / dark.length
  return score + Math.floor(Math.abs(share - 0.5) * 20) * 10
}

/** The modules of the QR code of `text`, row after row, `1` for a dark one. */
export function modules(text: string): { size: number; dark: Uint8Array } {
  const { version, words } = encode(new TextEncoder().encode(text))
  const size = version * 4 + 17
  const dark = new Uint8Array(size * size)
  /** What carries no data: the patterns a camera finds the code by, and what says how to read it. */
  const fixed = new Uint8Array(size * size)
  const set = (x: number, y: number, on: boolean | number) => {
    dark[y * size + x] = on ? 1 : 0
    fixed[y * size + x] = 1
  }

  for (let at = 0; at < size; at++) {
    set(6, at, at % 2 === 0)
    set(at, 6, at % 2 === 0)
  }
  for (const [left, top] of [[3, 3], [size - 4, 3], [3, size - 4]] as const) {
    for (let dy = -4; dy <= 4; dy++) {
      for (let dx = -4; dx <= 4; dx++) {
        const far = Math.max(Math.abs(dx), Math.abs(dy))
        const x = left + dx
        const y = top + dy
        if (x >= 0 && x < size && y >= 0 && y < size) set(x, y, far !== 2 && far !== 4)
      }
    }
  }
  if (version >= 2) {
    const aligned = Math.floor(version / 7) + 2
    const step = Math.ceil((version * 4 + 4) / (aligned * 2 - 2)) * 2
    const places = [6, ...Array.from({ length: aligned - 1 }, (_, at) => size - 7 - (aligned - 2 - at) * step)]
    const last = places.length - 1
    places.forEach((y, row) => {
      places.forEach((x, column) => {
        // Three of the corners already have a larger one.
        if ((row === 0 && (column === 0 || column === last)) || (row === last && column === 0)) return
        for (let dy = -2; dy <= 2; dy++) {
          for (let dx = -2; dx <= 2; dx++) set(x + dx, y + dy, Math.max(Math.abs(dx), Math.abs(dy)) !== 1)
        }
      })
    })
  }
  if (version >= 7) {
    const bits = checked(version, 0x1f25, 12)
    for (let at = 0; at < 18; at++) {
      const [a, b] = [size - 11 + (at % 3), Math.floor(at / 3)]
      set(a, b, (bits >> at) & 1)
      set(b, a, (bits >> at) & 1)
    }
  }

  /** The correction level and the mask, written twice beside the corners. */
  function format(mask: number) {
    const bits = checked(mask, 0x537, 10) ^ 0x5412
    for (let at = 0; at < 15; at++) {
      const on = (bits >> at) & 1
      const [x, y] = at < 6 ? [8, at] : at < 8 ? [8, at + 1] : at === 8 ? [7, 8] : [14 - at, 8]
      set(x, y, on)
      if (at < 8) set(size - 1 - at, 8, on)
      else set(8, size - 15 + at, on)
    }
    set(8, size - 8, 1)
  }
  format(0)

  // The words go up and down in pairs of columns, from the right.
  let bit = 0
  for (let right = size - 1, upward = true; right > 0; right -= 2, upward = !upward) {
    if (right === 6) right = 5
    for (let step = 0; step < size; step++) {
      const y = upward ? size - 1 - step : step
      for (const x of [right, right - 1]) {
        if (fixed[y * size + x]) continue
        dark[y * size + x] = ((words[bit >> 3] ?? 0) >> (7 - (bit & 7))) & 1
        bit++
      }
    }
  }

  const flip = (mask: number) => {
    const flips = MASKS[mask]!
    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++) if (!fixed[y * size + x] && flips(x, y)) dark[y * size + x]! ^= 1
    }
    format(mask)
  }
  let best = { mask: 0, score: Infinity }
  MASKS.forEach((_, mask) => {
    flip(mask)
    const score = penalty(dark, size)
    if (score < best.score) best = { mask, score }
    flip(mask)
  })
  flip(best.mask)
  return { size, dark }
}

/** The same as one path to draw, a square for each run of dark modules. */
export function qr(text: string): { size: number; path: string } {
  const { size, dark } = modules(text)
  let path = ''
  for (let y = 0; y < size; y++) {
    const row = dark.subarray(y * size, (y + 1) * size).join('')
    for (const run of row.matchAll(/1+/g)) path += `M${run.index} ${y}h${run[0].length}v1h-${run[0].length}z`
  }
  return { size, path }
}
