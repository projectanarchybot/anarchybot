/** Opus packets as the Ogg file the server reads, as RFC 7845 lays it out. */

/** Samples of one packet at 48 kHz, which is how Opus counts whatever it was made from: 20 ms. */
const PACKET = 960
/** As many as one page takes. */
const SEGMENTS = 255
/** What an encoder of Opus leaves silent at the start when it does not say: 6.5 ms. */
const LEFT_OUT = 312
const STREAM = 1

/** The head of a file whose encoder gives none: one channel, made from 16 kHz. */
export function opusHead(): Uint8Array {
  const head = new Uint8Array(19)
  head.set(new TextEncoder().encode('OpusHead'))
  const view = new DataView(head.buffer)
  view.setUint8(8, 1)
  view.setUint8(9, 1)
  view.setUint16(10, LEFT_OUT, true)
  view.setUint32(12, 16_000, true)
  return head
}

/** No vendor and no comment. */
const tags = () => new Uint8Array([...new TextEncoder().encode('OpusTags'), 0, 0, 0, 0, 0, 0, 0, 0])

const CRC = Uint32Array.from({ length: 256 }, (_, byte) => {
  let crc = byte << 24
  for (let bit = 0; bit < 8; bit++) crc = (crc << 1) ^ (crc & 0x80000000 ? 0x04c11db7 : 0)
  return crc >>> 0
})

const segmentsOf = (packet: Uint8Array) => Math.floor(packet.length / 255) + 1

function page(packets: Uint8Array[], kind: number, granule: number, number: number): Uint8Array<ArrayBuffer> {
  const table = packets.flatMap((packet) => [...Array<number>(segmentsOf(packet) - 1).fill(255), packet.length % 255])
  const bytes = new Uint8Array(27 + table.length + packets.reduce((sum, packet) => sum + packet.length, 0))
  bytes.set(new TextEncoder().encode('OggS'))
  const view = new DataView(bytes.buffer)
  view.setUint8(5, kind)
  view.setBigUint64(6, BigInt(granule), true)
  view.setUint32(14, STREAM, true)
  view.setUint32(18, number, true)
  view.setUint8(26, table.length)
  bytes.set(table, 27)
  let at = 27 + table.length
  for (const packet of packets) {
    bytes.set(packet, at)
    at += packet.length
  }
  view.setUint32(
    22,
    bytes.reduce((crc, byte) => ((crc << 8) ^ CRC[(crc >>> 24) ^ byte]!) >>> 0, 0),
    true,
  )
  return bytes
}

/** `samples` is how long the sound is at 48 kHz: what the packets hold past it is left out. */
export function oggOf(head: Uint8Array, packets: Uint8Array[], samples: number): Blob {
  const end = new DataView(head.buffer, head.byteOffset).getUint16(10, true) + samples
  const pages = [page([head], 2, 0, 0), page([tags()], 0, 0, 1)]
  let held: Uint8Array[] = []
  let segments = 0
  packets.forEach((packet, at) => {
    held.push(packet)
    segments += segmentsOf(packet)
    const next = packets[at + 1]
    if (next && segments + segmentsOf(next) <= SEGMENTS) return
    pages.push(page(held, next ? 0 : 4, next ? (at + 1) * PACKET : end, pages.length))
    held = []
    segments = 0
  })
  return new Blob(pages, { type: 'audio/ogg' })
}
