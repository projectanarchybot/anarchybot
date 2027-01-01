/** The window of the background and the photos given to it, as the screen tests use them. */
import type { Page } from '@playwright/test'

/** From Configurações, by way of its section of appearance when it is not the one open. */
export async function changeBackground(page: Page) {
  if (!page.url().endsWith('/aparencia')) await page.getByRole('link', { name: /^Aparência e conversa/ }).click()
  await page.getByRole('region', { name: 'Fundo' }).getByRole('button', { name: 'Alterar' }).click()
  return page.getByRole('dialog', { name: 'Fundo' })
}

/**
 * Gives the window a photo as a camera would, drawn in the page: all white, all black, noise, or
 * someone invented, which stays small as a file.
 */
export async function givePhoto(page: Page, fill: 'white' | 'black' | 'noise' | 'someone'): Promise<void> {
  const data = await page.evaluate((fill) => {
    const canvas = document.createElement('canvas')
    canvas.width = 2400
    canvas.height = 1600
    const pen = canvas.getContext('2d')!
    if (fill === 'noise') {
      const points = pen.createImageData(canvas.width, canvas.height)
      for (let at = 0; at < points.data.length; at++) points.data[at] = at % 4 === 3 ? 255 : Math.random() * 256
      pen.putImageData(points, 0, 0)
    } else if (fill === 'someone') {
      // A head and shoulders before a plain wall, in the middle, where a face is cut from.
      const disc = (color: string, x: number, y: number, radius: number) => {
        pen.fillStyle = color
        pen.beginPath()
        pen.arc(x, y, radius, 0, 2 * Math.PI)
        pen.fill()
      }
      pen.fillStyle = '#8fb8a8'
      pen.fillRect(0, 0, canvas.width, canvas.height)
      disc('#35506b', 1200, 1900, 700)
      disc('#4a2f27', 1200, 660, 420)
      disc('#d9a07a', 1200, 760, 350)
    } else {
      pen.fillStyle = fill
      pen.fillRect(0, 0, canvas.width, canvas.height)
    }
    return canvas.toDataURL('image/png').split(',')[1]!
  }, fill)
  await page.locator('dialog input[type=file]').setInputFiles({ name: 'foto.png', mimeType: 'image/png', buffer: Buffer.from(data, 'base64') })
}
