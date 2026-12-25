import { smallPicture } from '../lib/picture'

export type Shows = 'screen' | 'camera'

const LONGEST_SIDE = 1280
/** What the server takes of one picture. */
const LARGEST_PICTURE = 400 * 1024
/** The picture as compared with the one sent before it, in grays. */
const COMPARED = { width: 160, height: 90 }
/** A point changed this much is not the noise of a camera, and this many of them are a change. */
const CHANGED_BY = 24
const CHANGED_POINTS = 4

/** What the person shows in a call, looked at now and then and sent only when it changed. */
export class Showing {
  readonly kind: Shows
  readonly stream: MediaStream
  #video = document.createElement('video')
  #pen: CanvasRenderingContext2D | null
  #sent: Uint8ClampedArray | undefined
  #looking = false
  #send: (jpeg: Uint8Array) => void

  private constructor(kind: Shows, stream: MediaStream, send: (jpeg: Uint8Array) => void) {
    this.kind = kind
    this.stream = stream
    this.#send = send
    this.#video.muted = true
    this.#video.playsInline = true
    this.#video.srcObject = stream
    this.#pen = Object.assign(document.createElement('canvas'), COMPARED).getContext('2d', { willReadFrequently: true })
  }

  /** Asks for the screen or the camera. `ended` is called when the browser takes it back. */
  static async of(kind: Shows, send: (jpeg: Uint8Array) => void, ended: () => void): Promise<Showing> {
    const stream =
      kind === 'screen'
        ? await navigator.mediaDevices.getDisplayMedia({ video: true, audio: false })
        : await navigator.mediaDevices.getUserMedia({ video: { facingMode: 'environment' }, audio: false })
    const showing = new Showing(kind, stream, send)
    stream.getVideoTracks()[0]?.addEventListener('ended', ended)
    await showing.#video.play().catch(() => undefined)
    return showing
  }

  /** Sends what is shown now, unless it is what was sent before. */
  async look(): Promise<void> {
    const { videoWidth: width, videoHeight: height } = this.#video
    if (this.#looking || !this.#pen || width === 0) return
    this.#pen.drawImage(this.#video, 0, 0, COMPARED.width, COMPARED.height)
    const seen = this.#pen.getImageData(0, 0, COMPARED.width, COMPARED.height).data
    if (this.#sent && !changed(this.#sent, seen)) return
    this.#looking = true
    const jpeg = await smallPicture(this.#video, width, height, LONGEST_SIDE, LARGEST_PICTURE)
    this.#looking = false
    if (!jpeg || this.stream.getVideoTracks()[0]?.readyState !== 'live') return
    this.#sent = seen
    this.#send(new Uint8Array(await jpeg.arrayBuffer()))
  }

  /** The next look sends, changed or not: the other side may have lost the last one. */
  forget(): void {
    this.#sent = undefined
  }

  stop(): void {
    for (const track of this.stream.getTracks()) track.stop()
    this.#video.srcObject = null
  }
}

function changed(before: Uint8ClampedArray, now: Uint8ClampedArray): boolean {
  let points = 0
  // The green of each point is near enough its brightness.
  for (let at = 1; at < now.length; at += 4) {
    if (Math.abs(now[at]! - before[at]!) > CHANGED_BY && ++points >= CHANGED_POINTS) return true
  }
  return false
}
