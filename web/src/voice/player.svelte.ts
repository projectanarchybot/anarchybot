import { WAV_HEADER } from './sound'

/** Plays 16-bit samples as they arrive. One thing sounds at a time. */
class Player {
  /** What sounds now: the id of a message or of a recording. */
  key = $state<string>()
  paused = $state(false)
  elapsed = $state(0)
  /** The key of the last that could not be played. */
  failed = $state<string>()
  #stop: (() => void) | undefined
  #context: AudioContext | undefined

  toggle(key: string, rate: number, load: (signal: AbortSignal) => Promise<ReadableStream<Uint8Array>>): void {
    if (this.key !== key) return void this.#play(key, rate, load)
    this.paused = !this.paused
    void (this.paused ? this.#context?.suspend() : this.#context?.resume())
  }

  stop(): void {
    this.#stop?.()
  }

  async #play(key: string, rate: number, load: (signal: AbortSignal) => Promise<ReadableStream<Uint8Array>>) {
    this.stop()
    const context = new AudioContext()
    const abort = new AbortController()
    this.key = key
    this.paused = false
    this.elapsed = 0
    this.failed = undefined
    this.#context = context
    let start: number | undefined
    const clock = setInterval(() => {
      if (start !== undefined) this.elapsed = Math.max(0, context.currentTime - start) * 1000
    }, 200)
    this.#stop = () => {
      this.#stop = undefined
      this.key = undefined
      clearInterval(clock)
      abort.abort()
      void context.close()
    }
    const mine = this.#stop
    try {
      const reader = (await load(abort.signal)).getReader()
      // A recording comes as a WAV file, what is spoken as bare samples.
      let skip = rate === 16_000 ? WAV_HEADER : 0
      let carried = new Uint8Array()
      let next = 0
      let last: AudioBufferSourceNode | undefined
      for (let read = await reader.read(); !read.done; read = await reader.read()) {
        const bytes = new Uint8Array(carried.length + read.value.length)
        bytes.set(carried)
        bytes.set(read.value, carried.length)
        const skipped = Math.min(skip, bytes.length)
        skip -= skipped
        const count = (bytes.length - skipped) >> 1
        carried = bytes.slice(skipped + count * 2)
        if (count === 0) continue
        const view = new DataView(bytes.buffer, skipped, count * 2)
        const buffer = context.createBuffer(1, count, rate)
        const samples = buffer.getChannelData(0)
        for (let at = 0; at < count; at++) samples[at] = view.getInt16(at * 2, true) / 0x8000
        last = context.createBufferSource()
        last.buffer = buffer
        last.connect(context.destination)
        next = Math.max(next, context.currentTime)
        start ??= next
        last.start(next)
        next += buffer.duration
      }
      if (abort.signal.aborted) return
      if (last) last.onended = mine
      else mine()
    } catch {
      if (abort.signal.aborted) return
      mine()
      this.failed = key
    }
  }
}

export const player = new Player()
