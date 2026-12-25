/** A photo of the person made ready here in the browser, before it goes to the server. */
import { smallPicture } from '../lib/picture'

const LONGEST = 1920
/** What the server takes. */
const MOST = 600_000
/** What is written quietest on a dark menu, which is #c3cbd4, and how much of the photo shows through the menu. */
const QUIET = [195, 203, 212]
const THROUGH = 0.15

/** How light a colour is, as the reading of one colour over another counts it. */
function lightness(color: number[]): number {
  const [red, green, blue] = color.map((part) => {
    const share = part / 255
    return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * red! + 0.7152 * green! + 0.0722 * blue!
}

/** The colour of the menu over a photo: its own, darkened until what is written there reads. */
function menuColor(source: ImageBitmap): string {
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = 32
  const pen = canvas.getContext('2d')!
  pen.drawImage(source, 0, 0, 32, 32)
  const points = pen.getImageData(0, 0, 32, 32).data
  let color = [0, 1, 2].map((part) => points.reduce((sum, value, at) => (at % 4 === part ? sum + value : sum), 0) / 1024)
  // The worst a glass menu has behind it is white.
  const behind = () => lightness(color.map((part) => part * (1 - THROUGH) + 255 * THROUGH))
  while ((lightness(QUIET) + 0.05) / (behind() + 0.05) < 4.5) color = color.map((part) => part * 0.9)
  return `#${color.map((part) => Math.floor(part).toString(16).padStart(2, '0')).join('')}`
}

/** Nothing when this browser cannot open the picture or write it small. */
export async function prepared(file: File): Promise<{ photo: Blob; color: string } | undefined> {
  try {
    const source = await createImageBitmap(file, { imageOrientation: 'from-image' })
    const photo = await smallPicture(source, source.width, source.height, LONGEST, MOST, 'image/webp')
    return photo && { photo, color: menuColor(source) }
  } catch {
    return undefined
  }
}
