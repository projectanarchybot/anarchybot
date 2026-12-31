/** Sound in the browser: what the microphone hears, as the WAV the server takes, and playing. */
import { openMicrophone } from './mic'

/** What the server takes: WAV, one channel, 16 bits, at this rate. */
export const HEARD_RATE = 16_000
/** What the server speaks, raw. */
export const SPOKEN_RATE = 24_000
export const WAV_HEADER = 44
/** How long each piece of a long sound is. The server takes 25 MB in one file, and this is about 19. */
export const PIECE_SECONDS = 10 * 60
const PIECE = PIECE_SECONDS * HEARD_RATE

export type Level = {
  /** How loud it is now, from 0 to 1. */
  level: () => number
  close: () => void
}

/** Measures how loud a microphone is heard. Closing it lets the microphone go. */
export function levelOf(stream: MediaStream): Level {
  const context = new AudioContext()
  const analyser = context.createAnalyser()
  analyser.fftSize = 512
  context.createMediaStreamSource(stream).connect(analyser)
  const samples = new Float32Array(analyser.fftSize)
  return {
    level() {
      analyser.getFloatTimeDomainData(samples)
      const power = samples.reduce((sum, one) => sum + one * one, 0) / samples.length
      return Math.min(1, Math.sqrt(power) * 4)
    },
    close() {
      for (const track of stream.getTracks()) track.stop()
      void context.close()
    },
  }
}

export type Capture = {
  /** The chosen microphone was not there, and that of the system is heard. */
  fellBack: boolean
  /** How loud it is now, from 0 to 1. */
  level: () => number
  /** Nothing when it was stopped before anything was recorded. */
  stop: () => Promise<File | undefined>
  cancel: () => void
}

/** Fails when the browser has no microphone to give, or the person says no. */
export async function capture(): Promise<Capture> {
  const { stream, fellBack } = await openMicrophone()
  const { level, close: end } = levelOf(stream)
  const recorder = new MediaRecorder(stream)
  const chunks: Blob[] = []
  recorder.ondataavailable = ({ data }) => chunks.push(data)
  await new Promise((resolve, reject) => {
    recorder.onstart = resolve
    recorder.onerror = reject
    recorder.start()
  })
  return {
    fellBack,
    level,
    async stop() {
      await new Promise((resolve) => {
        recorder.onstop = resolve
        recorder.stop()
      })
      end()
      const sound = new Blob(chunks)
      if (sound.size === 0) return
      const [whole] = await wavPieces(sound, 'gravacao')
      return whole
    },
    cancel() {
      recorder.stop()
      end()
    },
  }
}

/** An empty recording of that many samples, its header written. */
export function wavOf(count: number): DataView<ArrayBuffer> {
  const view = new DataView(new ArrayBuffer(WAV_HEADER + count * 2))
  const text = (at: number, value: string) => [...value].forEach((letter, index) => view.setUint8(at + index, letter.charCodeAt(0)))
  text(0, 'RIFF')
  view.setUint32(4, 36 + count * 2, true)
  text(8, 'WAVEfmt ')
  view.setUint32(16, 16, true)
  view.setUint16(20, 1, true)
  view.setUint16(22, 1, true)
  view.setUint32(24, HEARD_RATE, true)
  view.setUint32(28, HEARD_RATE * 2, true)
  view.setUint16(32, 2, true)
  view.setUint16(34, 16, true)
  text(36, 'data')
  view.setUint32(40, count * 2, true)
  return view
}

/** Any sound the browser can read, in pieces the server takes. */
export async function wavPieces(sound: Blob, name: string): Promise<File[]> {
  const decoded = await new OfflineAudioContext(1, 1, HEARD_RATE).decodeAudioData(await sound.arrayBuffer())
  const channels = Array.from({ length: decoded.numberOfChannels }, (_, at) => decoded.getChannelData(at))
  const pieces: File[] = []
  for (let from = 0; from < decoded.length; from += PIECE) {
    const count = Math.min(PIECE, decoded.length - from)
    const view = wavOf(count)
    for (let index = 0; index < count; index++) {
      const mixed = channels.reduce((sum, channel) => sum + channel[from + index]!, 0) / channels.length
      view.setInt16(WAV_HEADER + index * 2, Math.max(-1, Math.min(1, mixed)) * 0x7fff, true)
    }
    const part = pieces.length === 0 ? '' : `-${pieces.length + 1}`
    pieces.push(new File([view], `${name}${part}.wav`, { type: 'audio/wav' }))
  }
  return pieces
}
