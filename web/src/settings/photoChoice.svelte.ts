import { onDestroy } from 'svelte'
import { toBase64 } from '../lib/base64'

/** A picture being chosen in a window: picked from the device, cut square and not kept yet. */
export class PhotoChoice {
  /** A photo not kept yet, `null` when the one kept is taken away, and nothing when it stays. */
  picked = $state.raw<{ bytes: Blob; url: string } | null>()
  cropping = $state.raw<ImageBitmap>()
  unreadable = $state(false)
  /** Back from the photo, the focus returns to the button that opened it. */
  back = false

  constructor() {
    onDestroy(() => this.#free())
  }

  /** What shows now, given where the one kept is. */
  shown(kept: string | undefined): string | undefined {
    return this.picked === undefined ? kept : this.picked?.url
  }

  async take(input: HTMLInputElement) {
    const file = input.files?.[0]
    input.value = ''
    if (!file) return
    this.unreadable = false
    try {
      this.cropping = await createImageBitmap(file, { imageOrientation: 'from-image' })
    } catch {
      this.unreadable = true
    }
  }

  use(bytes: Blob) {
    this.#free()
    this.picked = { bytes, url: URL.createObjectURL(bytes) }
    this.leave()
  }

  leave() {
    this.back = true
    this.cropping = undefined
  }

  /** The picture could not be made. */
  fail() {
    this.leave()
    this.unreadable = true
  }

  drop(kept: boolean) {
    this.#free()
    this.picked = kept ? null : undefined
  }

  /** The new one as the server takes it. */
  async made(): Promise<string | undefined> {
    return this.picked ? toBase64(new Uint8Array(await this.picked.bytes.arrayBuffer())) : undefined
  }

  #free() {
    if (this.picked) URL.revokeObjectURL(this.picked.url)
  }
}
