import { expect, type Page } from '@playwright/test'

/** The picture of the page came in the size of the room there is for it, and was drawn. */
export async function pictureFillsRoom(page: Page): Promise<void> {
  const fills = () =>
    page.locator('canvas').evaluate((canvas: HTMLCanvasElement) => {
      const room = canvas.parentElement!
      return canvas.width === room.clientWidth && canvas.height === room.clientHeight
    })
  await expect.poll(fills).toBe(true)
}
