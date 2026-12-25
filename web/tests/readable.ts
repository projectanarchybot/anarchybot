/** Whether what the menu says reads over what is behind it, by the picture of the screen. */
import type { Page } from '@playwright/test'

/** A word or an icon, where it is and the colour it is drawn in. */
type Mark = { what: string; least: number; color: string; x: number; y: number; width: number; height: number }

/** The words and the icons of the menu that are on screen, each icon by its button or its quiet colour. */
function marks(): Mark[] {
  const found: Mark[] = []
  const menu = document.querySelector('.menu-tone')!
  const seen = (element: Element, box: DOMRect) => {
    const at = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2)
    return box.width > 1 && box.height > 1 && at !== null && (element.contains(at) || at.contains(element))
  }
  const words = document.createTreeWalker(menu, NodeFilter.SHOW_TEXT)
  for (let node = words.nextNode(); node; node = words.nextNode()) {
    const element = node.parentElement!
    if (!node.textContent!.trim() || element.closest('.sr-only, [popover], dialog, svg, .icon')) continue
    const range = document.createRange()
    range.selectNodeContents(node)
    const whole = range.getBoundingClientRect()
    // Of a line cut short with dots, only what its box shows is on screen.
    const box = new DOMRect(whole.x, whole.y, Math.min(whole.right, element.getBoundingClientRect().right) - whole.x, whole.height)
    if (seen(element, box)) found.push({ what: node.textContent!.trim(), least: 4.5, color: getComputedStyle(element).color, x: box.x, y: box.y, width: box.width, height: box.height })
  }
  for (const icon of menu.querySelectorAll('header button .icon, footer a .icon, nav .icon.text-muted')) {
    const box = icon.getBoundingClientRect()
    if (seen(icon, box)) found.push({ what: `icon of ${icon.closest('a, button')?.getAttribute('aria-label') ?? ''}`, least: 3, color: getComputedStyle(icon).color, x: box.x, y: box.y, width: box.width, height: box.height })
  }
  return found
}

/** Hides what is measured. */
const HIDDEN =
  '.menu-tone, .menu-tone * { color: transparent !important; caret-color: transparent !important } .menu-tone :is(header button, footer a) .icon, .menu-tone .icon.text-muted { visibility: hidden }'

/**
 * Those that do not reach their contrast against the worst point behind them. They are hidden for
 * the picture, so that what is measured is only what is behind them.
 */
export async function contrasts(page: Page): Promise<string[]> {
  // What fades or comes in would be caught half way. What goes round for ever is left as it is.
  await page.evaluate(() => Promise.all(document.getAnimations().flatMap((one) => (one.effect?.getTiming().iterations === Infinity ? [] : [one.finished]))))
  await page.waitForTimeout(150)
  const found = await page.evaluate(marks)
  // A sheet of the page, for its policy takes no style written in it.
  await page.evaluate((rules) => {
    const sheet = new CSSStyleSheet()
    sheet.replaceSync(rules)
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet]
  }, HIDDEN)
  const picture = (await page.screenshot()).toString('base64')
  await page.evaluate(() => (document.adoptedStyleSheets = document.adoptedStyleSheets.slice(0, -1)))
  return page.evaluate(
    async ({ picture, found }) => {
      const bytes = Uint8Array.from(atob(picture), (letter) => letter.charCodeAt(0))
      const image = await createImageBitmap(new Blob([bytes], { type: 'image/png' }))
      const canvas = new OffscreenCanvas(image.width, image.height)
      const pen = canvas.getContext('2d', { willReadFrequently: true })!
      pen.drawImage(image, 0, 0)
      const lightness = (red: number, green: number, blue: number) => {
        const [r, g, b] = [red, green, blue].map((part) => (part / 255 <= 0.04045 ? part / 255 / 12.92 : ((part / 255 + 0.055) / 1.055) ** 2.4))
        return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!
      }
      /** Any way of writing a colour, read back as the canvas draws it. */
      const parts = (color: string) => {
        const one = new OffscreenCanvas(1, 1).getContext('2d')!
        one.fillStyle = color
        one.fillRect(0, 0, 1, 1)
        const [red, green, blue] = one.getImageData(0, 0, 1, 1).data
        return lightness(red!, green!, blue!)
      }
      return found.flatMap(({ what, least, color, x, y, width, height }) => {
        const points = pen.getImageData(Math.floor(x), Math.floor(y), Math.ceil(width), Math.ceil(height)).data
        const written = parts(color)
        let worst = 21
        for (let at = 0; at < points.length; at += 4) {
          const behind = lightness(points[at]!, points[at + 1]!, points[at + 2]!)
          worst = Math.min(worst, (Math.max(written, behind) + 0.05) / (Math.min(written, behind) + 0.05))
        }
        return worst < least ? [`${what}: ${worst.toFixed(2)}`] : []
      })
    },
    { picture, found },
  )
}
