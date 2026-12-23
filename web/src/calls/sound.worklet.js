/*
 * The sound of a call, on the thread of the audio. What the microphone takes goes out in pieces at the rate the server
 * hears, and what the server says plays as it comes, telling which sentence sounds.
 */
const HEARD_RATE = 16_000
const SPOKEN_RATE = 24_000
/** 50 ms of what is heard. */
const PIECE = 800

/** How loud, from 0 to 1, from the sum of the squares of that many samples. */
const loudness = (sum, count) => Math.min(1, Math.sqrt(sum / count) * 4)

class Microphone extends AudioWorkletProcessor {
  #piece = new Int16Array(PIECE)
  #at = 0
  #sum = 0
  /** Where in the next block the next sample is taken. */
  #next = 0

  process([[channel]]) {
    if (!channel) return true
    for (; this.#next < channel.length; this.#next += sampleRate / HEARD_RATE) {
      const from = Math.floor(this.#next)
      const here = channel[from]
      const sample = Math.max(-1, Math.min(1, here + ((channel[from + 1] ?? here) - here) * (this.#next - from)))
      this.#piece[this.#at++] = sample * 0x7fff
      this.#sum += sample * sample
      if (this.#at < PIECE) continue
      const samples = this.#piece.buffer
      this.port.postMessage({ samples, level: loudness(this.#sum, PIECE) }, [samples])
      this.#piece = new Int16Array(PIECE)
      this.#at = 0
      this.#sum = 0
    }
    this.#next -= channel.length
    return true
  }
}

class Speaker extends AudioWorkletProcessor {
  /** Pieces of samples, and before the first of each sentence its number. */
  #queue = []
  #at = 0
  #sounding = false
  #sum = 0
  #counted = 0

  constructor() {
    super()
    this.port.onmessage = ({ data }) => {
      if (data === 'clear') {
        this.#queue = []
        this.#at = 0
      } else if (data instanceof ArrayBuffer) this.#queue.push(Float32Array.from(new Int16Array(data), (sample) => sample / 0x8000))
      else this.#queue.push(data)
    }
  }

  process(_, [[out]]) {
    for (let index = 0; index < out.length; index++) {
      while (typeof this.#queue[0] === 'number') this.port.postMessage({ playing: this.#queue.shift() })
      const piece = this.#queue[0]
      if (!piece) break
      const from = Math.floor(this.#at)
      const here = piece[from]
      out[index] = here + ((piece[from + 1] ?? here) - here) * (this.#at - from)
      this.#sum += out[index] * out[index]
      this.#sounding = true
      this.#at += SPOKEN_RATE / sampleRate
      if (this.#at >= piece.length) {
        this.#at -= piece.length
        this.#queue.shift()
      }
    }
    this.#counted += out.length
    if (this.#counted >= sampleRate / 15) {
      this.port.postMessage({ level: loudness(this.#sum, this.#counted) })
      this.#sum = 0
      this.#counted = 0
    }
    if (this.#sounding && this.#queue.length === 0) {
      this.#sounding = false
      this.port.postMessage({ drained: true })
    }
    return true
  }
}

registerProcessor('call-microphone', Microphone)
registerProcessor('call-speaker', Speaker)
