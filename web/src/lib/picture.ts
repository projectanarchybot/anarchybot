/** From the better of them to the smaller, until the picture fits. */
const QUALITIES = [0.8, 0.6, 0.4]

/**
 * A picture made again small enough to send, with none of what a camera writes in a file: no side
 * longer than `longest` and no more than `most` bytes. Nothing when the browser cannot write that
 * kind, or the picture does not fit even at half the size.
 */
export async function smallPicture(source: CanvasImageSource, width: number, height: number, longest: number, most: number, type: 'image/jpeg' | 'image/webp' = 'image/jpeg'): Promise<Blob | undefined> {
  const canvas = document.createElement('canvas')
  const pen = canvas.getContext('2d')
  if (!pen || width === 0 || height === 0) return
  const fits = Math.min(1, longest / Math.max(width, height))
  for (const scale of [fits, fits / 2]) {
    canvas.width = Math.max(1, Math.round(width * scale))
    canvas.height = Math.max(1, Math.round(height * scale))
    pen.drawImage(source, 0, 0, canvas.width, canvas.height)
    for (const quality of QUALITIES) {
      const made = await new Promise<Blob | null>((done) => canvas.toBlob(done, type, quality))
      // A browser that cannot write the kind asked writes a PNG instead.
      if (made?.type !== type) return
      if (made.size <= most) return made
    }
  }
}
