// What the browser of who sends makes of a photo or a video that the server and the bots cannot
// read, so that the server needs no program for it.

/** One still frame for each of these seconds, between the fewest and the most: each one takes room in what a bot reads. */
const FRAME_EVERY_S = 10
const FEWEST_FRAMES = 3
export const MOST_FRAMES = 10
/** The longest side of a picture made here. */
const SIDE = 2048

/** What plays in the message. */
export const isSound = (name: string): boolean => /\.(mp3|m4a|wav|ogg|oga|opus|flac)$/i.test(name)

export const stemOf = (name: string): string => name.replace(/\.[^.]*$/, '')

async function jpeg(source: CanvasImageSource, width: number, height: number, side: number, name: string): Promise<File> {
  const scale = Math.min(1, side / Math.max(width, height))
  const canvas = new OffscreenCanvas(Math.round(width * scale), Math.round(height * scale))
  canvas.getContext('2d')!.drawImage(source, 0, 0, canvas.width, canvas.height)
  return new File([await canvas.convertToBlob({ type: 'image/jpeg', quality: 0.85 })], name, { type: 'image/jpeg' })
}

/** Waits for what the video says it did, and fails when it says it cannot. */
const once = (video: HTMLVideoElement, event: string, start: () => void): Promise<void> =>
  new Promise((resolve, reject) => {
    video.addEventListener(event, () => resolve(), { once: true })
    video.onerror = () => reject(new Error('unreadable'))
    start()
  })

async function frames(file: File): Promise<File[]> {
  const video = document.createElement('video')
  video.muted = true
  video.preload = 'auto'
  const address = URL.createObjectURL(file)
  try {
    await once(video, 'loadeddata', () => (video.src = address))
    const { duration, videoWidth, videoHeight } = video
    if (!videoWidth || !Number.isFinite(duration)) throw new Error('unreadable')
    const count = Math.min(MOST_FRAMES, Math.max(FEWEST_FRAMES, Math.ceil(duration / FRAME_EVERY_S)))
    const made: File[] = []
    for (let at = 0; at < count; at++) {
      await once(video, 'seeked', () => (video.currentTime = (duration * (at + 0.5)) / count))
      made.push(await jpeg(video, videoWidth, videoHeight, SIDE / 2, `${stemOf(file.name)}-quadro-${at + 1}.jpg`))
    }
    return made
  } finally {
    URL.revokeObjectURL(address)
  }
}

/** The pictures that stand for a HEIC photo or a video. Nothing when this browser cannot open it. */
export async function picturesOf(file: File, video: boolean): Promise<File[] | undefined> {
  try {
    if (video) return await frames(file)
    const photo = await createImageBitmap(file)
    return [await jpeg(photo, photo.width, photo.height, SIDE, `${stemOf(file.name)}.jpg`)]
  } catch {
    return undefined
  }
}
