import { afterEach, describe, expect, it, vi } from 'vitest'
import type { App } from '../lib/app.svelte'
import type { BrowserEvents } from '../lib/protocol'
import { BrowserSession } from './session.svelte'

const canvas = () => {
  const drawImage = vi.fn()
  return { drawImage, element: { width: 300, height: 150, getContext: () => ({ drawImage }) } as unknown as HTMLCanvasElement }
}

const picture = { width: 800, height: 600, close: vi.fn() }

describe('the picture of the browser', () => {
  afterEach(() => vi.unstubAllGlobals())

  // A telephone turned there and back swaps the canvas, and a page that stands still sends nothing new.
  it('is painted again on the canvas that takes the place of the first', async () => {
    vi.stubGlobal('createImageBitmap', () => Promise.resolve(picture))
    let events: BrowserEvents | undefined
    const app = { browserLine: (_: string, heard: BrowserEvents) => ((events = heard), { send: vi.fn(), close: vi.fn() }) }
    const session = new BrowserSession(app as unknown as App)
    session.connect('a')
    const first = canvas()
    session.canvas = first.element
    await new Promise<void>((shown) => events!.picture(new Blob(), shown))
    expect(first.drawImage).toHaveBeenCalledWith(picture, 0, 0)

    const second = canvas()
    session.canvas = second.element
    expect(second.drawImage).toHaveBeenCalledWith(picture, 0, 0)
    expect([second.element.width, second.element.height]).toEqual([800, 600])
  })
})
