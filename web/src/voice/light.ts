/** What goes to the server to be heard, made light where the browser can. */
import { oggOf, opusHead } from './ogg'
import { HEARD_RATE, WAV_HEADER } from './sound'

/** Bits a second. Of four rates heard, the one that changed the fewest words of the WAV. */
const BITRATE = 12_000

/** The recording as Opus, about a tenth of its weight, or as it is where that cannot be made. */
export async function light(wav: Blob): Promise<Blob> {
  if (typeof AudioEncoder === 'undefined') return wav
  try {
    const opus = await encoded(new Int16Array(await wav.arrayBuffer(), WAV_HEADER))
    return opus.size < wav.size ? opus : wav
  } catch {
    return wav
  }
}

async function encoded(samples: Int16Array): Promise<Blob> {
  const packets: Uint8Array[] = []
  let head: Uint8Array | undefined
  let failed: DOMException | undefined
  const encoder = new AudioEncoder({
    output(chunk, about) {
      const described = about?.decoderConfig?.description
      if (described) head ??= new Uint8Array(ArrayBuffer.isView(described) ? described.buffer : described).slice()
      const packet = new Uint8Array(chunk.byteLength)
      chunk.copyTo(packet)
      packets.push(packet)
    },
    error: (error) => (failed = error),
  })
  encoder.configure({ codec: 'opus', sampleRate: HEARD_RATE, numberOfChannels: 1, bitrate: BITRATE })
  // Silence after, so that the end of what was said is not left inside the encoder.
  const padded = new Int16Array(samples.length + HEARD_RATE / 50)
  padded.set(samples)
  const data = new AudioData({ format: 's16', sampleRate: HEARD_RATE, numberOfChannels: 1, numberOfFrames: padded.length, timestamp: 0, data: padded })
  encoder.encode(data)
  data.close()
  await encoder.flush()
  encoder.close()
  if (failed || packets.length === 0) throw failed ?? new Error('nothing was encoded')
  return oggOf(head ?? opusHead(), packets, samples.length * (48_000 / HEARD_RATE))
}
