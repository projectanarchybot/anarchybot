/** The window of the background and the photos given to it, as the screen tests use them. */
import type { Page } from '@playwright/test'

/** From Configurações, on the screen already there. */
export async function changeBackground(page: Page) {
  await page.getByRole('region', { name: 'Fundo' }).getByRole('button', { name: 'Mudar' }).click()
  return page.getByRole('dialog', { name: 'Fundo' })
}

/** Gives the window a photo as a camera would, drawn in the page: all white, all black, or noise. */
export async function givePhoto(page: Page, fill: 'white' | 'black' | 'noise'): Promise<void> {
  const data = await page.evaluate((fill) => {
    const canvas = document.createElement('canvas')
    canvas.width = 2400
    canvas.height = 1600
    const pen = canvas.getContext('2d')!
    if (fill === 'noise') {
      const points = pen.createImageData(canvas.width, canvas.height)
      for (let at = 0; at < points.data.length; at++) points.data[at] = at % 4 === 3 ? 255 : Math.random() * 256
      pen.putImageData(points, 0, 0)
    } else {
      pen.fillStyle = fill
      pen.fillRect(0, 0, canvas.width, canvas.height)
    }
    return canvas.toDataURL('image/png').split(',')[1]!
  }, fill)
  await page.locator('dialog input[type=file]').setInputFiles({ name: 'foto.png', mimeType: 'image/png', buffer: Buffer.from(data, 'base64') })
}
